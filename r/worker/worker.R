# Copyright (c) 2026 Aarush Bhat
# SPDX-License-Identifier: MPL-2.0
# This Source Code Form is subject to the terms of the Mozilla Public
# License, v. 2.0. If a copy of the MPL was not distributed with this
# file, You can obtain one at https://mozilla.org/MPL/2.0/.
# RTiculate R worker: protocol v1 loop.
#
# Speaks line-delimited JSON on stdin/stdout (docs/TECHNICAL_SPEC.md
# section 4). The worker is the single source of truth for code
# generation: the GUI sends an analysis id plus typed parameters, this
# script builds the R call, deparses it, and returns the exact code with
# the results. Runs under `Rscript --vanilla worker.R` in two modes:
# persistent (one process per app instance) and stateless (one batch per
# invocation, used by the golden-file tests).
#
# Only base R + jsonlite are required for the protocol loop itself.

olland <- NULL

.worker <- new.env(parent = emptyenv())
.worker$datasets <- list()
.worker$paths <- list()
.worker$names <- list()
.worker$next_dataset_id <- 1L

.wlog <- function(...) {
  cat(..., "\n", sep = "", file = stdout())
  flush.console()
}

.werr <- function(id = NULL, code, message, recoverable = TRUE) {
  .wlog(jsonlite::toJSON(list(
    id = id,
    status = "error",
    error = list(code = code, message = message, recoverable = recoverable)
  ), auto_unbox = TRUE, null = "null"))
}

.wout <- function(payload) {
  .wlog(jsonlite::toJSON(payload, auto_unbox = TRUE, null = "null",
                          digits = NA))
}

# --- dataset loading -------------------------------------------------------

.read_meta <- function(meta_path) {
  if (is.null(meta_path) || !nzchar(meta_path) || !file.exists(meta_path)) {
    return(list())
  }
  tryCatch(jsonlite::fromJSON(meta_path, simplifyVector = FALSE),
           error = function(e) list())
}

.var_info <- function(x, name, label) {
  vtype <- switch(class(x)[1],
    numeric = "numeric", integer = "integer", factor = "factor",
    character = "character", Date = "date", POSIXct = "date", "character")
  list(name = name, type = vtype, missing = sum(is.na(x)),
       label = if (is.null(label)) NULL else label)
}

handle_load_data <- function(id, req) {
  path <- req$path
  if (!file.exists(path)) {
    return(.werr(id, "E_FILE_NOT_FOUND",
                 paste0("File not found: ", path)))
  }
  ext <- tolower(tools::file_ext(path))
  df <- tryCatch({
    if (ext == "sav") {
      if (!requireNamespace("haven", quietly = TRUE)) {
        stop("The haven package is required for SPSS files.", call. = FALSE)
      }
      as.data.frame(haven::read_sav(path))
    } else if (ext %in% c("xlsx", "xls")) {
      if (!requireNamespace("readxl", quietly = TRUE)) {
        stop("The readxl package is required for Excel files.", call. = FALSE)
      }
      as.data.frame(readxl::read_excel(path))
    } else {
      utils::read.csv(path, stringsAsFactors = FALSE, check.names = FALSE)
    }
  }, error = function(e) e)
  if (inherits(df, "error")) {
    return(.werr(id, "E_READ_FAILED", conditionMessage(df)))
  }

  # Every dataset reports its grid-source path: for CSV/TSV the original
  # file, for Excel/SPSS a CSV mirror the worker writes. The GUI reads this
  # file for its grid and transforms write back to it, so it stays the
  # single shared truth regardless of source format. Always present, so
  # dataset switches can retarget the grid correctly.
  session_csv <- path
  if (ext == "tsv") {
    df <- utils::read.delim(path, stringsAsFactors = FALSE,
                            check.names = FALSE)
  } else if (ext == "sav") {
    if (!requireNamespace("haven", quietly = TRUE)) {
      stop("The haven package is required for SPSS files.", call. = FALSE)
    }
    df <- as.data.frame(haven::read_sav(path))
  } else if (ext %in% c("xlsx", "xls")) {
    if (!requireNamespace("readxl", quietly = TRUE)) {
      stop("The readxl package is required for Excel files.", call. = FALSE)
    }
    df <- as.data.frame(readxl::read_excel(path))
  } else {
    df <- utils::read.csv(path, stringsAsFactors = FALSE, check.names = FALSE)
  }
  if (ext != "csv" && ext != "tsv") {
    session_csv <- paste0(tools::file_path_sans_ext(path), ".import.csv")
    utils::write.csv(df, session_csv, row.names = FALSE, na = "")
    df <- utils::read.csv(session_csv, stringsAsFactors = FALSE,
                          check.names = FALSE)
  }

  meta <- .read_meta(req$meta_path)
  labels <- if (!is.null(meta$labels)) meta$labels else list()

  handle <- as.character(.worker$next_dataset_id)
  .worker$next_dataset_id <- .worker$next_dataset_id + 1L
  .worker$datasets[[handle]] <- df
  .worker$paths[[handle]] <- session_csv
  # The display name survives transforms only if it is stored here:
  # transform responses rebuild the metadata from these maps, and the
  # GUI announces switches with this name ("sleep.csv", not "dataset 1").
  .worker$names[[handle]] <- basename(path)

  vars <- lapply(names(df), function(nm) {
    .var_info(df[[nm]], nm, labels[[nm]])
  })
  .wout(list(id = id, status = "dataset", dataset = list(
    n_rows = nrow(df), n_vars = ncol(df), variables = vars,
    handle = handle,
    file_name = basename(path),
    session_csv = session_csv)))
}

# --- user eval -------------------------------------------------------------

handle_eval <- function(id, req) {
  code <- req$code
  env <- new.env(parent = globalenv())
  requested <- req$dataset
  if (!is.null(requested)) {
    # The GUI pins `df` to the dataset its grid and df hint show as
    # active, so a console line always runs against what the user is
    # looking at rather than whichever file happened to load last.
    handle <- as.character(requested)
    if (!handle %in% names(.worker$datasets)) {
      return(.werr(id, "E_NO_DATASET",
                   paste0("No dataset with handle ", handle, " is loaded.")))
    }
    assign("df", .worker$datasets[[handle]], envir = env)
  } else if (length(.worker$datasets) > 0) {
    # No handle (scripted use): expose the most recent dataset as `df`,
    # a course-friendly default.
    for (h in names(.worker$datasets)) {
      assign("df", .worker$datasets[[h]], envir = env)
    }
  }
  # Console semantics: errors are part of the conversation, not a
  # protocol failure. An R error returns as status done with the error
  # text in the output stream, prefixed "Error:" like the R prompt.
  output <- paste(capture.output(
    result <- tryCatch(
      withCallingHandlers(
        eval(parse(text = code), envir = env),
        warning = function(w) { invokeRestart("muffleWarning") }),
      error = function(e) paste0("Error: ", conditionMessage(e)))
  ), collapse = "\n")
  if (is.character(result) && startsWith(result, "Error: ")) {
    output <- if (nzchar(output)) paste(output, result, sep = "\n") else result
  } else if (!is.null(result) && !identical(result, invisible(NULL))) {
    printed <- paste(capture.output(print(result)), collapse = "\n")
    output <- if (nzchar(output)) paste(output, printed, sep = "\n") else printed
  }
  .wout(list(id = id, status = "done", syntax = "", results = list(),
             output = output))
}

# --- transforms (sort / filter / compute) -----------------------------------
#
# Base R codegen, chosen at M2 for maximal course transferability: the
# syntax a student sees here is the syntax their course teaches. Each
# transform mutates the worker's dataset, writes it back to the session
# file (the file is the shared truth between GUI and worker), and returns
# the generated syntax plus the updated variable metadata.

.parse_expr <- function(text) {
  # Returns list(ok, expr, message): the message carries R's own parse
  # error (e.g. "unexpected ')'") so a rejected expression teaches the
  # fix instead of just blocking.
  if (is.null(text) || !nzchar(trimws(text))) {
    return(list(ok = FALSE, message = "The expression is empty."))
  }
  parsed <- tryCatch(parse(text = text), error = function(e) e)
  if (inherits(parsed, "error")) {
    # R prefixes "<text>:1:11: " and appends the echoed line plus a caret;
    # speech only needs the first line's actual complaint.
    msg <- strsplit(conditionMessage(parsed), "
", fixed = TRUE)[[1]][1]
    msg <- sub("^<text>:[0-9]+:[0-9]+: ", "", msg)
    return(list(ok = FALSE, message = msg))
  }
  if (length(parsed) != 1L) {
    return(list(ok = FALSE,
                message = "Enter exactly one expression."))
  }
  list(ok = TRUE, expr = parsed[[1L]])
}

.dataset_info_payload <- function(handle, df) {
  vars <- lapply(names(df), function(nm) {
    .var_info(df[[nm]], nm, NULL)
  })
  # file_name and session_csv must ride along on every response: the GUI
  # names dataset switches with the first and retargets its grid from the
  # second, so a transform that drops them turns the dataset into
  # "dataset 1" and can leave the grid pointing at the wrong file.
  list(n_rows = nrow(df), n_vars = ncol(df), variables = vars,
       handle = handle,
       file_name = if (!is.null(.worker$names[[handle]])) {
         .worker$names[[handle]]
       } else {
         basename(.worker$paths[[handle]])
       },
       session_csv = .worker$paths[[handle]])
}

.write_back <- function(handle, df) {
  path <- .worker$paths[[handle]]
  utils::write.csv(df, path, row.names = FALSE, na = "")
  # Re-read so worker state matches exactly what the GUI will see.
  df <- utils::read.csv(path, stringsAsFactors = FALSE, check.names = FALSE)
  .worker$datasets[[handle]] <- df
  df
}

.handle_transform <- function(id, req) {
  handle <- as.character(req$dataset)
  df <- .worker$datasets[[handle]]
  if (is.null(df)) {
    return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
  }
  params <- req$params
  op <- req$op_name

  if (identical(op, "sort")) {
    var <- params$var
    if (is.null(var) || !var %in% names(df)) {
      return(.werr(id, "E_VAR_NOT_FOUND", "Sort variable must be a column of the dataset."))
    }
    decreasing <- isTRUE(params$descending)
    # The order call is built with as.call (bquote cannot splice into the
    # name slot of `$`), then spliced into the row-subscript slot with
    # bquote so the deparsed syntax is textbook:
    #   df <- df[order(df$extra, decreasing = TRUE), ]
    order_call <- as.call(list(
      as.name("order"),
      as.call(list(as.name("$"), as.name("df"), as.name(var))),
      decreasing = decreasing))
    call <- bquote(df <- df[.(order_call), ])
    syntax <- paste(deparse(call, width.cutoff = 500L), collapse = " ")
    df <- tryCatch(eval(call), error = function(e) e)
    if (inherits(df, "error")) {
      return(.werr(id, "E_TRANSFORM_FAILED", conditionMessage(df)))
    }
    df <- .write_back(handle, df)
    summary <- sprintf("Sorted by %s %s, %d rows.",
                       var, if (decreasing) "descending" else "ascending", nrow(df))

  } else if (identical(op, "filter")) {
    pe <- .parse_expr(params$expr %||% "")
    if (!pe$ok) {
      return(.werr(id, "E_BAD_EXPRESSION", pe$message))
    }
    expr <- pe$expr
    call <- bquote(df <- subset(df, .(expr)))
    syntax <- paste(deparse(call, width.cutoff = 500L), collapse = " ")
    before <- nrow(df)
    df <- tryCatch(eval(call), error = function(e) e)
    if (inherits(df, "error")) {
      return(.werr(id, "E_TRANSFORM_FAILED", conditionMessage(df)))
    }
    df <- .write_back(handle, df)
    summary <- sprintf("Filter applied: %d of %d rows remain.",
                       nrow(df), before)

  } else if (identical(op, "compute")) {
    name <- params$name
    if (is.null(name) || !identical(name, make.names(name))) {
      return(.werr(id, "E_BAD_NAME",
          "Variable names must be valid R names (letters, digits, dot, underscore; not starting with a digit)."))
    }
    pe <- .parse_expr(params$expr %||% "")
    if (!pe$ok) {
      return(.werr(id, "E_BAD_EXPRESSION", pe$message))
    }
    expr <- pe$expr
    # as.call for the same reason as sort; deparses to: df$delta <- with(df, abs(extra))
    call <- as.call(list(
      as.name("<-"),
      as.call(list(as.name("$"), as.name("df"), as.name(name))),
      as.call(list(as.name("with"), as.name("df"), expr))))
    syntax <- paste(deparse(call, width.cutoff = 500L), collapse = " ")
    # The assignment runs for its side effect on df: an assignment
    # expression's VALUE is the assigned vector, and taking that as df
    # would replace the dataset with a bare column.
    err <- tryCatch({ eval(call); NULL }, error = function(e) e)
    if (inherits(err, "error")) {
      return(.werr(id, "E_TRANSFORM_FAILED", conditionMessage(err)))
    }
    df <- .write_back(handle, df)
    summary <- sprintf("Computed variable %s (%s, %d missing).",
                       name, class(df[[name]])[1], sum(is.na(df[[name]])))

  } else if (identical(op, "recode")) {
    var <- params$var
    if (is.null(var) || !var %in% names(df)) {
      return(.werr(id, "E_VAR_NOT_FOUND", "Recode variable must be a column of the dataset."))
    }
    pairs <- params$pairs
    if (is.null(pairs) || length(pairs) == 0) {
      return(.werr(id, "E_BAD_EXPRESSION",
          "Provide at least one old = new mapping."))
    }
    # Build chained ifelse: the last pair is evaluated last so earlier
    # mappings win. String values must be quoted by the caller ("control"),
    # numbers work bare (1).
    # One eager subset-assignment per pair: df[["g"]][df[["g"]] == 1] <- 11.
    # Unlike nested ifelse (whose unmatched branches R evaluates lazily and
    # can silently skip bad symbols), the replacement value here is always
    # evaluated, so a typo like control (unquoted) errors immediately.
    pairs_list <- lapply(pairs, function(p) {
      from_expr <- tryCatch(parse(text = p$from)[[1]], error = function(e) NULL)
      to_expr <- tryCatch(parse(text = p$new)[[1]], error = function(e) NULL)
      if (is.null(from_expr) || is.null(to_expr)) return(NULL)
      list(from_expr = from_expr, to_expr = to_expr)
    })
    if (any(vapply(pairs_list, is.null, logical(1)))) {
      return(.werr(id, "E_BAD_EXPRESSION",
          "Every old and new value must be a valid R expression."))
    }
    stmts <- character(0)
    for (p in pairs_list) {
      target <- as.call(list(
        as.name("["),
        as.call(list(as.name("[["), as.name("df"), var)),
        as.call(list(
          as.name("=="),
          as.call(list(as.name("[["), as.name("df"), var)),
          p$from_expr))))
      stmt <- as.call(list(
        as.name("<-"), target, p$to_expr))
      stmts <- c(stmts, paste(deparse(stmt, width.cutoff = 500L), collapse = " "))
      err <- tryCatch({ eval(stmt); NULL }, error = function(e) e)
      if (inherits(err, "error")) {
        return(.werr(id, "E_TRANSFORM_FAILED", conditionMessage(err)))
      }
    }
    syntax <- paste(stmts, collapse = "
")
    df <- .write_back(handle, df)
    # Recoding to quoted values turns the whole column into text (R
    # coerces on subassignment), which surprises analyses downstream -
    # mean() of a text column is NA - so the summary says what the column
    # became.
    summary <- sprintf("Recoded variable %s with %d mapping(s); the column is now %s.",
                       var, length(pairs_list),
                       if (is.numeric(df[[var]])) "numeric" else "text")
  } else {
    return(.werr(id, "E_UNKNOWN_TRANSFORM",
                 paste0("Unknown transform: ", op)))
  }

  .wout(list(id = id, status = "done", syntax = syntax, results = list(),
             spoken_summary = summary,
             dataset = .dataset_info_payload(handle, df)))
}

# --- analyses (the registry grows as milestones land) ----------------------

# PNG for a plot: saved next to the dataset's session copy so the GUI
# can embed it into the results HTML.
.plot_png <- function(dataset, var, label) {
  base <- .worker$paths[[as.character(dataset)]]
  dir <- dirname(base)
  file.path(dir, paste0(tools::file_path_sans_ext(basename(base)),
                        "-", var, "-", label, ".png"))
}

.registry <- list(
  anova.oneway = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) {
      return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
    }
    dv <- req$params$dv; group <- req$params$group
    if (is.null(dv) || is.null(group) ||
        !all(c(dv, group) %in% names(df))) {
      return(.werr(id, "E_VAR_NOT_FOUND",
          "Dependent and grouping variables must be columns of the dataset."))
    }
    x_num <- suppressWarnings(as.numeric(df[[dv]]))
    if (all(is.na(x_num))) {
      return(.werr(id, "E_VAR_TYPE",
          paste0("Variable '", dv, "' is not numeric.")))
    }
    formula_call <- as.call(list(
      as.name("~"),
      as.call(list(as.name("$"), as.name("df"), as.name(dv))),
      as.call(list(as.name("$"), as.name("df"), as.name(group)))))
    # `::` is itself a call: as.name("stats::aov") would look up a single
    # symbol literally named "stats::aov".
    call <- as.call(list(
      as.call(list(as.name("::"), as.name("stats"), as.name("aov"))),
      formula_call))
    syntax <- paste(deparse(call, width.cutoff = 500L), collapse = " ")
    fit <- tryCatch(eval(call), error = function(e) e)
    if (inherits(fit, "error")) {
      return(.werr(id, "E_ANALYSIS_FAILED", conditionMessage(fit)))
    }
    s <- summary(fit)[[1]]
    df_vals <- as.numeric(s$Df)
    ss <- as.numeric(s[["Sum Sq"]])
    ms <- as.numeric(s[["Mean Sq"]])
    f_val <- if (length(s[["F value"]]) > 1) as.numeric(s[["F value"]])[1] else NA
    p_val <- if (length(s[["Pr(>F)"]]) > 1) as.numeric(s[["Pr(>F)"]])[1] else NA
    eta2 <- ss[1] / sum(ss)

    anova_rows <- list(
      list(df_vals[1], ss[1], ms[1], f_val, p_val),
      list(df_vals[2], ss[2], ms[2], NULL, NULL))
    anova_table <- list(
      kind = "table",
      title = sprintf("One-way ANOVA: %s by %s", dv, group),
      columns = list(
        list(name = "term", label = "term", type = "string"),
        list(name = "df", label = "df", type = "number"),
        list(name = "sum_sq", label = "Sum of Squares", type = "number", fmt = ".2f"),
        list(name = "mean_sq", label = "Mean Square", type = "number", fmt = ".2f"),
        list(name = "F", label = "F", type = "number", fmt = ".2f"),
        list(name = "p", label = "p", type = "number", fmt = "p")),
      rows = list(
        c(group, anova_rows[[1]]),
        c("Residuals", anova_rows[[2]])))

    effect_table <- list(
      kind = "table",
      title = "Effect size",
      columns = list(
        list(name = "eta_squared", label = "Eta-squared", type = "number", fmt = ".3f")),
      rows = list(list(eta2)))

    # Assumption checks ride along as notes, never blocking the result.
    notes <- list()
    if (requireNamespace("car", quietly = TRUE)) {
      lev <- tryCatch(
        car::leveneTest(df[[dv]], as.factor(df[[group]])),
        error = function(e) e)
      if (!inherits(lev, "error")) {
        lp <- as.numeric(lev[1, "Pr(>F)"])
        verdict <- if (lp < 0.05) {
          "Variances differ across groups; consider Welch's ANOVA."
        } else {
          "Variances are homogeneous across groups."
        }
        notes <- c(notes, list(list(kind = "note", level = "info",
            text = sprintf("Levene's test for equality of variances: F = %.2f, p = %.3f. %s",
                           as.numeric(lev[1, "F value"]), lp, verdict))))
      }
    }
    shap <- tryCatch(shapiro.test(residuals(fit)), error = function(e) e)
    if (!inherits(shap, "error")) {
      sp <- unname(shap$p.value)
      verdict <- if (sp < 0.05) {
        "Residuals deviate from normality; consider a nonparametric alternative."
      } else {
        "Residuals are consistent with normality."
      }
      notes <- c(notes, list(list(kind = "note", level = "info",
          text = sprintf("Shapiro-Wilk test on residuals: W = %.3f, p = %.3f. %s",
                         unname(shap$statistic), sp, verdict))))
    }

    summary <- sprintf(
      "One-way ANOVA of %s by %s: F(%d, %d) = %.2f, %s. Eta-squared = %.2f.",
      dv, group, df_vals[1], df_vals[2], f_val,
      if (is.na(p_val)) "p unavailable" else if (p_val < 0.001) "p < .001" else sprintf("p = %.3f", p_val),
      eta2)
    .wout(list(id = id, status = "done", syntax = syntax, results = c(
      list(anova_table, effect_table), notes),
      spoken_summary = summary))
  },

  regression.linear = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) {
      return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
    }
    dv <- req$params$dv
    ivs <- unlist(req$params$ivs)
    if (is.null(dv) || !dv %in% names(df)) {
      return(.werr(id, "E_VAR_NOT_FOUND",
          "Dependent variable must be a column of the dataset."))
    }
    if (is.null(ivs) || length(ivs) == 0 ||
        !all(ivs %in% names(df))) {
      return(.werr(id, "E_VAR_NOT_FOUND",
          "Every predictor must be a column of the dataset."))
    }
    x_num <- suppressWarnings(as.numeric(df[[dv]]))
    if (all(is.na(x_num))) {
      return(.werr(id, "E_VAR_TYPE",
          paste0("Variable '", dv, "' is not numeric.")))
    }
    # Right side folds left: extra ~ age + dose builds as
    # extra ~ (age + dose) with + left-associative, matching course syntax.
    d_var <- function(v) as.call(list(as.name("$"), as.name("df"), as.name(v)))
    rhs <- d_var(ivs[1])
    if (length(ivs) > 1) {
      for (k in 2:length(ivs)) {
        rhs <- as.call(list(as.name("+"), rhs, d_var(ivs[k])))
      }
    }
    formula_call <- as.call(list(
      as.name("~"), d_var(dv), rhs))
    call <- as.call(list(
      as.call(list(as.name("::"), as.name("stats"), as.name("lm"))),
      formula_call))
    syntax <- paste(deparse(call, width.cutoff = 500L), collapse = " ")
    fit <- tryCatch(eval(call), error = function(e) e)
    if (inherits(fit, "error")) {
      return(.werr(id, "E_ANALYSIS_FAILED", conditionMessage(fit)))
    }
    s <- summary(fit)
    coef_mat <- s$coefficients
    coef_rows <- lapply(seq_len(nrow(coef_mat)), function(i) {
      # Terms carry the codegen's df$ prefix; the display name drops it.
      term <- sub("^df[$]", "", rownames(coef_mat)[i])
      list(term, as.numeric(coef_mat[i, 1]),
           as.numeric(coef_mat[i, 2]), as.numeric(coef_mat[i, 3]),
           as.numeric(coef_mat[i, 4]))
    })
    coef_table <- list(
      kind = "table",
      title = "Coefficients",
      columns = list(
        list(name = "term", label = "term", type = "string"),
        list(name = "estimate", label = "Estimate", type = "number", fmt = ".3f"),
        list(name = "std_error", label = "Std. Error", type = "number", fmt = ".3f"),
        list(name = "t", label = "t", type = "number", fmt = ".2f"),
        list(name = "p", label = "p", type = "number", fmt = "p")),
      rows = coef_rows)

    r2 <- unname(s$r.squared)
    adj <- unname(s$adj.r.squared)
    fstat <- s$fstatistic
    has_f <- !is.null(fstat)
    f_val <- if (has_f) unname(fstat[1]) else NULL
    df1 <- if (has_f) unname(fstat[2]) else NULL
    df2 <- if (has_f) unname(fstat[3]) else NULL
    p_val <- if (has_f) pf(fstat[1], fstat[2], fstat[3], lower.tail = FALSE) else NULL
    fit_table <- list(
      kind = "table",
      title = "Model fit",
      columns = list(
        list(name = "r_squared", label = "R-squared", type = "number", fmt = ".3f"),
        list(name = "adj_r_squared", label = "Adjusted R-squared", type = "number", fmt = ".3f"),
        list(name = "F", label = "F", type = "number", fmt = ".2f"),
        list(name = "df1", label = "df (model)", type = "integer"),
        list(name = "df2", label = "df (residual)", type = "integer"),
        list(name = "p", label = "p", type = "number", fmt = "p")),
      rows = list(list(r2, adj, f_val, df1, df2, p_val)))

    p_txt <- if (is.null(p_val)) "p unavailable" else if (p_val < 0.001) "p < .001" else sprintf("p = %.3f", p_val)
    summary <- sprintf(
      "Linear regression of %s on %s: R-squared = %.2f, %s%s. %d observations.",
      dv, paste(ivs, collapse = ", "), r2,
      if (has_f) sprintf("F(%d, %d) = %.2f, ", df1, df2, f_val) else "",
      p_txt, nobs(fit))
    .wout(list(id = id, status = "done", syntax = syntax, results = list(
      coef_table, fit_table),
      spoken_summary = summary))
  },

  frequencies = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) {
      return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
    }
    vars <- unlist(req$params$vars)
    if (is.null(vars) || length(vars) == 0 || !all(vars %in% names(df))) {
      return(.werr(id, "E_VAR_NOT_FOUND",
          "Every frequency variable must be a column of the dataset."))
    }

    blocks <- list()
    summaries <- list()
    for (v in vars) {
      x <- df[[v]]
      x_f <- as.factor(x)
      tbl <- table(x_f)
      levels_nm <- names(tbl)
      counts <- as.numeric(tbl)
      valid <- sum(counts)
      pcts <- counts / valid * 100
      cum <- cumsum(pcts)
      rows <- lapply(seq_along(levels_nm), function(i) {
        list(levels_nm[i], counts[i], pcts[i], pcts[i], cum[i])
      })
      blocks <- c(blocks, list(list(
        kind = "table",
        title = sprintf("Frequencies: %s", v),
        columns = list(
          list(name = "level", label = "Level", type = "string"),
          list(name = "count", label = "Count", type = "integer"),
          list(name = "percent", label = "Percent", type = "number", fmt = ".1f"),
          list(name = "valid_percent", label = "Valid percent", type = "number", fmt = ".1f"),
          list(name = "cum_percent", label = "Cumulative percent", type = "number", fmt = ".1f")),
        rows = rows)))
      top <- which.max(counts)
      summaries <- c(summaries, sprintf(
        "%s: %d levels, most frequent %s (%d of %d valid).",
        v, length(levels_nm), levels_nm[top], counts[top], valid))
    }
    .wout(list(id = id, status = "done",
      syntax = sprintf("table(df[%s])",
        paste0("c(", paste0("'", vars, "'", collapse = ", "), ")")),
      results = blocks,
      spoken_summary = paste(summaries, collapse = " ")))
  },

  descriptives = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) {
      return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
    }
    vars <- unlist(req$params$vars)
    if (is.null(vars) || length(vars) == 0 || !all(vars %in% names(df))) {
      return(.werr(id, "E_VAR_NOT_FOUND",
          "Every summary variable must be a column of the dataset."))
    }
    by <- req$params$by
    if (!is.null(by) && (!by %in% names(df))) {
      return(.werr(id, "E_VAR_NOT_FOUND",
          "The grouping variable must be a column of the dataset."))
    }
    for (v in vars) {
      if (all(is.na(suppressWarnings(as.numeric(df[[v]])))) &&
          !is.numeric(df[[v]]) && !is.integer(df[[v]])) {
        return(.werr(id, "E_VAR_TYPE",
            paste0("Variable '", v, "' is not numeric.")))
      }
    }

    stat_line <- function(x) c(
      n = sum(!is.na(x)), missing = sum(is.na(x)),
      mean = mean(x), sd = sd(x), median = median(x),
      min = min(x), max = max(x))
    vars_json <- paste0("c(",
      paste0("'", vars, "'", collapse = ", "), ")")

    if (is.null(by)) {
      code <- sprintf(paste0(
        "t(sapply(df[%s], function(x) c(n = sum(!is.na(x)), ",
        "missing = sum(is.na(x)), mean = mean(x), sd = sd(x), ",
        "median = median(x), min = min(x), max = max(x))))"), vars_json)
      rows <- list(); row_labels <- list()
      for (v in vars) {
        rows <- c(rows, list(stat_line(df[[v]])))
        row_labels <- c(row_labels, v)
      }
    } else {
      code <- sprintf(paste0(
        "do.call(rbind, lapply(split(df[%s], df[[\"%s\"]]), function(dd) ",
        "t(sapply(dd, function(x) c(n = sum(!is.na(x)), ",
        "missing = sum(is.na(x)), mean = mean(x), sd = sd(x), ",
        "median = median(x), min = min(x), max = max(x))))))"), vars_json, by)
      splits <- split(df[vars], df[[by]])
      rows <- list(); row_labels <- list()
      for (lvl in names(splits)) {
        dd <- splits[[lvl]]
        for (v in vars) {
          rows <- c(rows, list(stat_line(dd[[v]])))
          row_labels <- c(row_labels, paste0(v, " (", by, " = ", lvl, ")"))
        }
      }
    }

    # Row vectors carry R names (n, mean, ...); jsonlite would serialize a
    # named list as a JSON object, which the GUI's typed decoder rejects.
    # Strip names so every row is a plain JSON array with label first.
    titled_rows <- mapply(
      function(r, lab) unname(c(list(label = lab), unname(r))),
      rows, row_labels, SIMPLIFY = FALSE)
    table_block <- list(
      kind = "table",
      title = if (is.null(by)) "Descriptives" else paste0("Descriptives by ", by),
      columns = list(
        list(name = "variable", label = "variable", type = "string"),
        list(name = "n", label = "N", type = "integer"),
        list(name = "missing", label = "Missing", type = "integer"),
        list(name = "mean", label = "Mean", type = "number", fmt = ".2f"),
        list(name = "sd", label = "Std. deviation", type = "number", fmt = ".3f"),
        list(name = "median", label = "Median", type = "number", fmt = ".2f"),
        list(name = "min", label = "Minimum", type = "number", fmt = ".2f"),
        list(name = "max", label = "Maximum", type = "number", fmt = ".2f")),
      rows = titled_rows)

    summary <- sprintf(
      "Descriptives for %s%s.",
      paste(vars, collapse = ", "),
      if (is.null(by)) "" else paste0(" by ", by))
    .wout(list(id = id, status = "done", syntax = code, results = list(
      table_block), spoken_summary = summary))
  },

  chisq.independence = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) {
      return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
    }
    row <- req$params$row; col <- req$params$col
    if (is.null(row) || is.null(col) ||
        !all(c(row, col) %in% names(df))) {
      return(.werr(id, "E_VAR_NOT_FOUND",
          "Both variables must be columns of the dataset."))
    }
    correct <- !identical(req$params$correct, FALSE)
    if (identical(row, col)) {
      return(.werr(id, "E_SAME_VARIABLE",
          "Row and column are the same variable; choose two different categorical variables for a test of independence."))
    }
    call <- as.call(list(
      as.name("chisq.test"),
      as.call(list(
        as.name("table"),
        as.call(list(as.name("$"), as.name("df"), as.name(row))),
        as.call(list(as.name("$"), as.name("df"), as.name(col))))),
      correct = correct))
    syntax <- paste(deparse(call, width.cutoff = 500L), collapse = " ")
    fit <- tryCatch(eval(call), error = function(e) e)
    if (inherits(fit, "error")) {
      return(.werr(id, "E_ANALYSIS_FAILED", conditionMessage(fit)))
    }
    stat <- unname(fit$statistic)
    df_val <- unname(fit$parameter)
    p <- unname(fit$p.value)
    n <- sum(fit$observed)
    k <- min(dim(fit$observed))
    v <- sqrt(stat / (n * (k - 1)))

    obs_rows <- lapply(seq_len(nrow(fit$observed)), function(i) {
      as.list(fit$observed[i, ])
    })
    obs_cols <- lapply(colnames(fit$observed), function(cn) {
      list(name = cn, label = cn, type = "number")
    })
    obs_table <- list(
      kind = "table",
      title = sprintf("Observed counts (%s by %s)", row, col),
      columns = c(list(list(name = "row", label = row, type = "string")),
                  obs_cols),
      rows = obs_rows)

    v_table <- list(
      kind = "table",
      title = "Effect size",
      columns = list(
        list(name = "cramers_v", label = "Cramer's V", type = "number", fmt = ".3f")),
      rows = list(list(v)))

    notes <- list()
    expected <- unlist(as.list(fit$expected))
    if (any(expected < 5)) {
      notes <- list(list(kind = "note", level = "warning",
          text = "Some expected counts are below 5; the chi-square approximation may be unreliable. Consider Fisher's exact test."))
    }

    summary <- sprintf(
      "Chi-square test of independence%s: X-squared (%d df) = %.2f, %s; Cramer's V = %.2f.",
      if (correct && k == 2) " with Yates' continuity correction" else "",
      df_val, stat,
      if (p < 0.001) "p < .001" else sprintf("p = %.3f", p), v)
    .wout(list(id = id, status = "done", syntax = syntax, results = c(
      list(list(kind = "table",
           title = "Pearson's Chi-squared test",
           columns = list(
             list(name = "x2", label = "X-squared", type = "number", fmt = ".2f"),
             list(name = "df", label = "df", type = "integer"),
             list(name = "p", label = "p", type = "number", fmt = "p")),
           rows = list(list(stat, df_val, p))),
           v_table),
      notes),
      spoken_summary = summary))
  },

  correlation = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) {
      return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
    }
    x <- req$params$x; y <- req$params$y
    method <- req$params$method %||% "pearson"
    if (!method %in% c("pearson", "spearman")) {
      return(.werr(id, "E_BAD_NAME",
          "Method must be 'pearson' or 'spearman'."))
    }
    if (is.null(x) || is.null(y) ||
        !all(c(x, y) %in% names(df))) {
      return(.werr(id, "E_VAR_NOT_FOUND",
          "Both variables must be columns of the dataset."))
    }
    alternative <- req$params$alternative %||% "two.sided"
    call <- as.call(list(
      as.name("cor.test"),
      as.call(list(as.name("$"), as.name("df"), as.name(x))),
      as.call(list(as.name("$"), as.name("df"), as.name(y))),
      alternative = alternative,
      method = method))
    syntax <- paste(deparse(call, width.cutoff = 500L), collapse = " ")
    fit <- tryCatch(eval(call), error = function(e) e)
    if (inherits(fit, "error")) {
      return(.werr(id, "E_ANALYSIS_FAILED", conditionMessage(fit)))
    }
    est <- unname(fit$estimate)
    stat <- unname(fit$statistic)
    p <- unname(fit$p.value)
    if (identical(method, "pearson")) {
      df_val <- unname(fit$parameter)
      columns <- list(
        list(name = "r", label = "r", type = "number", fmt = ".3f"),
        list(name = "t", label = "t", type = "number", fmt = ".3f"),
        list(name = "df", label = "df", type = "number"),
        list(name = "p", label = "p", type = "number", fmt = "p"),
        list(name = "ci_low", label = "95% CI lower", type = "number", fmt = ".3f"),
        list(name = "ci_high", label = "95% CI upper", type = "number", fmt = ".3f"))
      ci <- unname(fit$conf.int)
      rows <- list(list(est, stat, df_val, p, ci[1], ci[2]))
      desc <- sprintf("r = %.3f", est)
    } else {
      columns <- list(
        list(name = "rho", label = "rho (Spearman's rho)", type = "number", fmt = ".3f"),
        list(name = "S", label = "S", type = "number", fmt = ".1f"),
        list(name = "p", label = "p", type = "number", fmt = "p"))
      rows <- list(list(est, stat, p))
      desc <- sprintf("rho = %.3f", est)
    }
    summary <- sprintf(
      "%s correlation between %s and %s: %s, %s.",
      if (method == "pearson") "Pearson" else "Spearman", x, y, desc,
      if (p < 0.001) "p < .001" else sprintf("p = %.3f", p))
    .wout(list(id = id, status = "done", syntax = syntax, results = list(
      list(kind = "table",
           title = sprintf("%s correlation: %s and %s",
                           if (method == "pearson") "Pearson" else "Spearman",
                           x, y),
           columns = columns, rows = rows)),
      spoken_summary = summary))
  },

  t_test.independent = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) return(.werr(id, "E_NO_DATASET",
        "No dataset loaded with that handle.", recoverable = TRUE))
    dv <- req$params$dv; group <- req$params$group
    if (is.null(dv) || is.null(group) ||
        !all(c(dv, group) %in% names(df))) {
      return(.werr(id, "E_VAR_NOT_FOUND",
          "Test and grouping variables must be columns of the dataset."))
    }
    x_num <- suppressWarnings(as.numeric(df[[dv]]))
    if (all(is.na(x_num))) {
      return(.werr(id, "E_VAR_TYPE",
          paste0("Variable '", dv, "' is not numeric.")))
    }
    alternative <- req$params$alternative %||% "two.sided"
    var_equal <- req$params$var_equal %||% TRUE
    ci <- req$params$ci_level %||% 0.95

    call <- bquote(stats::t.test(
      formula = .(as.name(dv)) ~ .(as.name(group)),
      data = df, alternative = .(alternative),
      var.equal = .(var_equal), conf.level = .(ci)))
    code <- paste(deparse(call, width.cutoff = 500L), collapse = " ")

    fit <- tryCatch(eval(call), error = function(e) e)
    if (inherits(fit, "error")) {
      return(.werr(id, "E_ANALYSIS_FAILED", conditionMessage(fit)))
    }
    ci_row <- as.numeric(fit$conf.int)
    est <- unname(fit$estimate)
    rows <- list(list(
      unname(fit$statistic), unname(fit$parameter), unname(fit$p.value),
      est[1], est[2], ci_row[1], ci_row[2]))
    columns <- list(
      list(name = "t", label = "t", type = "number", fmt = ".3f"),
      list(name = "df", label = "df", type = "number"),
      list(name = "p", label = "p", type = "number", fmt = "p"),
      list(name = "mean1", label = "mean (group 1)", type = "number", fmt = ".2f"),
      list(name = "mean2", label = "mean (group 2)", type = "number", fmt = ".2f"),
      list(name = "ci_low", label = "95% CI lower", type = "number", fmt = ".3f"),
      list(name = "ci_high", label = "95% CI upper", type = "number", fmt = ".3f"))
    p <- unname(fit$p.value)
    direction <- if (est[1] > est[2]) "higher" else "lower"
    summary <- sprintf(
      "Independent samples t-test: t(%.1f) = %.2f, %s; means %.2f versus %.2f, the first group scored %s.",
      unname(fit$parameter), unname(fit$statistic),
      if (p < 0.001) "p < .001" else sprintf("p = %.3f", p),
      est[1], est[2], direction)
    .wout(list(id = id, status = "done", syntax = code, results = list(
      list(kind = "table",
           title = "Independent Samples T-Test",
           columns = columns, rows = rows)),
      spoken_summary = summary))
  },

  # --- graphs: data-first plots --------------------------------------------

  plot.histogram = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) {
      return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
    }
    var <- req$params$var
    if (is.null(var) || !var %in% names(df)) {
      return(.werr(id, "E_VAR_NOT_FOUND",
                   "The histogram variable must be a column of the dataset."))
    }
    if (!is.numeric(df[[var]])) {
      return(.werr(id, "E_PLOT_NOT_NUMERIC",
                   paste0("Histograms need a numeric column; ", var,
                          " is ", class(df[[var]])[1], ".")))
    }
    x <- df[[var]][!is.na(df[[var]])]
    h <- graphics::hist(x, plot = FALSE)
    png_path <- .plot_png(req$dataset, var, "histogram")
    grDevices::png(png_path, width = 900, height = 600, res = 120)
    graphics::hist(x, col = "#4a7ebb",
                   main = paste("Histogram of", var), xlab = var)
    grDevices::dev.off()
    bins <- lapply(seq_along(h$counts), function(i) {
      list(h$breaks[i], h$breaks[i + 1], unname(h$counts[i]))
    })
    tallest <- which.max(h$counts)
    summary <- sprintf(
      paste0("Histogram of %s: %d values in %d bins; the tallest bin ",
             "covers %g to %g with %d values."),
      var, length(x), length(h$counts),
      h$breaks[tallest], h$breaks[tallest + 1], h$counts[tallest])
    plot_call <- as.call(list(
      as.name("hist"),
      as.call(list(as.name("$"), as.name("df"), as.name(var))),
      xlab = var))
    .wout(list(id = id, status = "done",
               syntax = paste(deparse(plot_call, width.cutoff = 500L),
                              collapse = " "),
               results = list(
                 list(kind = "table",
                      title = paste("Histogram bins:", var),
                      columns = list(
                        list(name = "from", label = "Bin from",
                             type = "numeric"),
                        list(name = "to", label = "Bin to",
                             type = "numeric"),
                        list(name = "count", label = "Count",
                             type = "integer")),
                      rows = bins),
                 list(kind = "plot", title = paste("Histogram of", var),
                      format = "png", path = png_path,
                      description = list(summary = summary)),
                 list(kind = "note", level = "info",
                      text = paste0("Image saved to ", png_path))),
               spoken_summary = summary))
  },

  plot.boxplot = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) {
      return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
    }
    var <- req$params$var
    if (is.null(var) || !var %in% names(df)) {
      return(.werr(id, "E_VAR_NOT_FOUND",
                   "The boxplot variable must be a column of the dataset."))
    }
    if (!is.numeric(df[[var]])) {
      return(.werr(id, "E_PLOT_NOT_NUMERIC",
                   paste0("Boxplots need a numeric column; ", var,
                          " is ", class(df[[var]])[1], ".")))
    }
    x <- df[[var]][!is.na(df[[var]])]
    bx <- graphics::boxplot(x, plot = FALSE)
    stats <- bx$stats[, 1]
    labels <- c("Lower whisker", "Lower hinge (Q1)", "Median",
                "Upper hinge (Q3)", "Upper whisker")
    rows <- lapply(seq_along(stats), function(i) {
      list(labels[i], unname(stats[i]))
    })
    png_path <- .plot_png(req$dataset, var, "boxplot")
    grDevices::png(png_path, width = 900, height = 600, res = 120)
    graphics::boxplot(x, horizontal = TRUE,
                      main = paste("Boxplot of", var), xlab = var)
    grDevices::dev.off()
    outlier_text <- if (length(bx$out) == 0) {
      "no outliers"
    } else {
      paste0(length(bx$out), " outlier(s): ",
             paste(round(bx$out, 3), collapse = ", "))
    }
    summary <- sprintf("Boxplot of %s: median %g, range %g to %g, %s.",
                       var, stats[3], stats[1], stats[5], outlier_text)
    plot_call <- as.call(list(
      as.name("boxplot"),
      as.call(list(as.name("$"), as.name("df"), as.name(var))),
      horizontal = TRUE,
      xlab = var))
    .wout(list(id = id, status = "done",
               syntax = paste(deparse(plot_call, width.cutoff = 500L),
                              collapse = " "),
               results = list(
                 list(kind = "table",
                      title = paste("Boxplot summary:", var),
                      columns = list(
                        list(name = "statistic", label = "Statistic",
                             type = "string"),
                        list(name = "value", label = "Value",
                             type = "numeric")),
                      rows = rows),
                 list(kind = "plot", title = paste("Boxplot of", var),
                      format = "png", path = png_path,
                      description = list(summary = summary)),
                 list(kind = "note", level = "info",
                      text = paste0("Image saved to ", png_path))),
               spoken_summary = summary))
  },

  plot.barplot = function(id, req) {
    df <- .worker$datasets[[as.character(req$dataset)]]
    if (is.null(df)) {
      return(.werr(id, "E_NO_DATASET", "No dataset loaded with that handle."))
    }
    var <- req$params$var
    if (is.null(var) || !var %in% names(df)) {
      return(.werr(id, "E_VAR_NOT_FOUND",
                   "The bar plot variable must be a column of the dataset."))
    }
    counts <- table(df[[var]])
    if (length(counts) == 0) {
      return(.werr(id, "E_PLOT_EMPTY",
                   paste0("The column ", var, " has no values to plot.")))
    }
    png_path <- .plot_png(req$dataset, var, "barplot")
    grDevices::png(png_path, width = 900, height = 600, res = 120)
    graphics::barplot(counts, col = "#4a7ebb",
                      main = paste("Bar plot of", var),
                      xlab = var, ylab = "Count")
    grDevices::dev.off()
    cat_names <- names(counts)
    rows <- lapply(seq_along(counts), function(i) {
      list(cat_names[i], unname(counts[i]))
    })
    top <- which.max(counts)
    summary <- sprintf(
      paste0("Bar plot of %s: %d categories; most frequent %s with %d ",
             "values."),
      var, length(counts), cat_names[top], counts[top])
    plot_call <- as.call(list(
      as.name("barplot"),
      as.call(list(as.name("table"),
                   as.call(list(as.name("$"), as.name("df"), as.name(var)))))))
    .wout(list(id = id, status = "done",
               syntax = paste(deparse(plot_call, width.cutoff = 500L),
                              collapse = " "),
               results = list(
                 list(kind = "table",
                      title = paste("Counts:", var),
                      columns = list(
                        list(name = "category", label = "Category",
                             type = "string"),
                        list(name = "count", label = "Count",
                             type = "integer")),
                      rows = rows),
                 list(kind = "plot", title = paste("Bar plot of", var),
                      format = "png", path = png_path,
                      description = list(summary = summary)),
                 list(kind = "note", level = "info",
                      text = paste0("Image saved to ", png_path))),
               spoken_summary = summary))
  }
)

`%||%` <- function(a, b) if (is.null(a)) b else a

# --- save (write a loaded dataset back out to a path) -----------------------

handle_save <- function(id, req) {
  handle <- as.character(req$dataset)
  df <- .worker$datasets[[handle]]
  if (is.null(df)) {
    return(.werr(id, "E_NO_DATASET",
                 paste0("No dataset with handle ", handle, " is loaded.")))
  }
  path <- req$path
  ext <- tolower(tools::file_ext(path))
  err <- tryCatch({
    if (ext == "xlsx") {
      if (!requireNamespace("writexl", quietly = TRUE)) {
        stop("The writexl package is required for Excel files.", call. = FALSE)
      }
      writexl::write_xlsx(df, path)
    } else if (ext == "sav") {
      if (!requireNamespace("haven", quietly = TRUE)) {
        stop("The haven package is required for SPSS files.", call. = FALSE)
      }
      haven::write_sav(df, path)
    } else {
      utils::write.csv(df, path, row.names = FALSE, na = "")
    }
    NULL
  }, error = function(e) e)
  if (inherits(err, "error")) {
    return(.werr(id, "E_SAVE_FAILED", conditionMessage(err)))
  }
  .wout(list(id = id, status = "done", syntax = "", results = list(),
             spoken_summary = paste0("Saved ", basename(path), ".")))
}

# --- dispatch loop ----------------------------------------------------------

handle_line <- function(line) {
  req <- tryCatch(jsonlite::fromJSON(line, simplifyVector = FALSE),
                  error = function(e) NULL)
  if (is.null(req)) return(.werr(NULL, "E_BAD_JSON", "Request line is not valid JSON."))
  id <- req$id
  op <- req$op
  switch(op,
    init = .wout(list(status = "init_ok", engine = list(
      r = paste(R.version$major, R.version$minor, sep = "."),
      packages = list(jsonlite = as.character(packageVersion("jsonlite"))),
      capabilities = c("eval", "load_data", names(.registry))))),
    load_data = handle_load_data(id, req),
    eval = handle_eval(id, req),
    save = handle_save(id, req),
    transform = .handle_transform(id, req),
    analyze = {
      fn <- .registry[[req$analysis]]
      if (is.null(fn)) {
        .werr(id, "E_UNKNOWN_ANALYSIS",
              paste0("No analysis registered: ", req$analysis))
      } else {
        fn(id, req)
      }
    },
    shutdown = { .wout(list(status = "done", id = id, syntax = "",
                            results = list())); quit(save = "no", status = 0) },
    .werr(id, "E_UNKNOWN_OP", paste0("Unknown op: ", op))
  )
}

main <- function() {
  stdin <- file("stdin", open = "r")
  repeat {
    line <- readLines(stdin, n = 1L, warn = FALSE)
    if (length(line) == 0L) break  # EOF: client closed stdin
    if (nzchar(trimws(line))) {
      tryCatch(handle_line(line),
               error = function(e) .werr(NULL, "E_WORKER_INTERNAL",
                   conditionMessage(e), recoverable = FALSE))
    }
  }
}

main()
