# Golden-file test runner for the R worker.
#
# Feeds a scripted request sequence to the worker over stdin and asserts:
#   - the independent-samples t-test against the canonical Cushny & Peebles
#     sleep-data values (the numbers in R's own ?sleep documentation for
#     the equal-variance test): t = -1.8608, df = 18, p = .07919,
#     means 0.75 and 2.33, CI [-3.3639, 0.2039];
#   - the sort/filter/compute transforms: clean textbook syntax, correct
#     row/column counts, correct final state.
#
# Transforms mutate the loaded file, so the test loads a temp COPY and the
# fixture stays pristine for repeat runs.
#
# Run from the repository root:
#   tools/R/app/bin/x64/Rscript.exe tests/engine/golden/run_golden.R

`%||%` <- function(a, b) if (is.null(a)) b else a

if (!file.exists("r/worker/worker.R") ||
    !file.exists("tests/engine/golden/fixtures/sleep.csv")) {
  stop("run from the repository root: Rscript tests/engine/golden/run_golden.R")
}

fail <- function(msg) stop("GOLDEN TEST FAILED: ", msg, call. = FALSE)

worker <- "r/worker/worker.R"
rscript <- file.path(R.home("bin"), "Rscript")

session <- file.path(tempdir(), "sleep_session.csv")
ok <- file.copy("tests/engine/golden/fixtures/sleep.csv", session,
                overwrite = TRUE)
if (!ok) fail("could not create the temp session file")

# Excel/SPSS import fixtures: created on the fly so no binaries in git,
# then loaded through the worker to prove both converters.
xlsx_file <- file.path(tempdir(), "sleep_import.xlsx")
sav_file <- file.path(tempdir(), "sleep_import.sav")
writexl::write_xlsx(
  data.frame(extra = c(0.7, -1.6, -0.2, -1.2, -0.1, 3.4, 3.7, 0.8, 0.0,
                       2.0, 1.9, 0.8, 1.1, 0.1, -0.1, 4.4, 5.5, 1.6, 4.6, 3.4),
             group = c(1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                       2, 2, 2, 2, 2, 2, 2, 2, 2, 2)),
  xlsx_file)
haven::write_sav(
  data.frame(extra = c(0.7, -1.6, -0.2, -1.2, -0.1, 3.4, 3.7, 0.8, 0.0,
                       2.0, 1.9, 0.8, 1.1, 0.1, -0.1, 4.4, 5.5, 1.6, 4.6, 3.4),
             group = c(1, 1, 1, 1, 1, 1, 1, 1, 1, 1,
                       2, 2, 2, 2, 2, 2, 2, 2, 2, 2)),
  sav_file)

# Save round-trip targets: the save op overwrites these placeholders, and
# the reloads must see the edited dataset (10 rows, 3 vars).
saved_xlsx <- file.path(tempdir(), "rticulate_saved.xlsx")
saved_sav <- file.path(tempdir(), "rticulate_saved.sav")
file.create(saved_xlsx, saved_sav)

requests <- c(
  '{"op":"init","v":1}',
  paste0('{"op":"load_data","id":1,"path":',
         jsonlite::toJSON(session, auto_unbox = TRUE), "}"),
  '{"op":"analyze","id":2,"analysis":"t_test.independent","dataset":1,"params":{"dv":"extra","group":"group","var_equal":true,"alternative":"two.sided","ci_level":0.95}}',
  '{"op":"eval","id":3,"code":"nrow(df)"}',
  '{"op":"analyze","id":31,"analysis":"correlation","dataset":1,"params":{"x":"extra","y":"group","method":"pearson"}}',
  '{"op":"analyze","id":43,"analysis":"anova.oneway","dataset":1,"params":{"dv":"extra","group":"group"}}',
  '{"op":"analyze","id":44,"analysis":"regression.linear","dataset":1,"params":{"dv":"extra","ivs":["group"]}}',
  '{"op":"analyze","id":45,"analysis":"descriptives","dataset":1,"params":{"vars":["extra"],"by":"group"}}',
  '{"op":"analyze","id":46,"analysis":"frequencies","dataset":1,"params":{"vars":["group"]}}',
  '{"op":"transform","id":4,"dataset":1,"op_name":"compute","params":{"name":"delta","expr":"abs(extra)"}}',
  '{"op":"transform","id":5,"dataset":1,"op_name":"sort","params":{"var":"extra","descending":true}}',
  '{"op":"transform","id":6,"dataset":1,"op_name":"filter","params":{"expr":"group == 1"}}',
  '{"op":"eval","id":7,"code":"paste(nrow(df), ncol(df), df$extra[1], df$delta[1])"}',
  '{"op":"transform","id":47,"dataset":1,"op_name":"recode","params":{"var":"group","pairs":[{"from":"1","new":"11"},{"from":"2","new":"22"}]}}',
  '{"op":"eval","id":48,"code":"paste(sort(unique(df$group)), collapse = \",\\")"}',
  paste0('{"op":"load_data","id":50,"path":',
         jsonlite::toJSON(normalizePath(xlsx_file, winslash = "/"), auto_unbox = TRUE), "}"),
  '{"op":"transform","id":51,"dataset":2,"op_name":"sort","params":{"var":"extra","descending":true}}',
  '{"op":"eval","id":52,"code":"paste(nrow(df), df$extra[1])"}',
  paste0('{"op":"load_data","id":53,"path":',
         jsonlite::toJSON(normalizePath(sav_file, winslash = "/"), auto_unbox = TRUE), "}"),
  '{"op":"eval","id":54,"code":"nrow(df)"}',
  '{"op":"load_data","id":41,"path":"tests/engine/golden/fixtures/treatment_outcome.csv"}',
  '{"op":"analyze","id":42,"analysis":"chisq.independence","dataset":4,"params":{"row":"treatment","col":"outcome","correct":true}}',
  '{"op":"eval","id":60,"code":"mean(df$extra)","dataset":1}',
  '{"op":"eval","id":61,"code":"nrow(df)","dataset":4}',
  '{"op":"transform","id":62,"dataset":1,"op_name":"recode","params":{"var":"extra","pairs":[{"from":"0.7","new":"\\"sleepy\\""}]}}',
  paste0('{"op":"save","id":63,"dataset":1,"path":',
         jsonlite::toJSON(saved_xlsx, auto_unbox = TRUE), "}"),
  paste0('{"op":"load_data","id":64,"path":',
         jsonlite::toJSON(saved_xlsx, auto_unbox = TRUE), "}"),
  '{"op":"eval","id":65,"code":"nrow(df)","dataset":5}',
  paste0('{"op":"save","id":66,"dataset":1,"path":',
         jsonlite::toJSON(saved_sav, auto_unbox = TRUE), "}"),
  paste0('{"op":"load_data","id":67,"path":',
         jsonlite::toJSON(saved_sav, auto_unbox = TRUE), "}"),
  '{"op":"eval","id":68,"code":"nrow(df)","dataset":6}',
  '{"op":"analyze","id":69,"analysis":"plot.histogram","dataset":1,"params":{"var":"delta"}}',
  '{"op":"analyze","id":70,"analysis":"plot.boxplot","dataset":1,"params":{"var":"delta"}}',
  '{"op":"analyze","id":71,"analysis":"plot.barplot","dataset":1,"params":{"var":"group"}}',
  '{"op":"shutdown"}'
)

# Feed the request lines straight to the worker stdin.

output <- system2(rscript, c("--vanilla", shQuote(worker)),
                  input = requests, stdout = TRUE, stderr = FALSE)

lines <- output[startsWith(trimws(output), "{")]
parsed <- lapply(lines, jsonlite::fromJSON, simplifyVector = FALSE)
for (dbg_i in seq_along(parsed)) {
  cat("DBG", dbg_i, parsed[[dbg_i]]$status, format(parsed[[dbg_i]]$id),
      substr(if (!is.null(parsed[[dbg_i]]$syntax)) parsed[[dbg_i]]$syntax else "", 1, 30), "
")
}
if (length(parsed) < 15L) {
  fail(paste0("expected at least 17 responses, got ", length(parsed)))
}

init <- parsed[[1]]
if (!identical(init$status, "init_ok")) fail("first response is not init_ok")
if (!grepl("^4[.]", init$engine$r)) fail("unexpected R version")

dataset <- parsed[[2]]
if (!identical(dataset$status, "dataset")) fail("expected dataset response")
if (!identical(dataset$dataset$n_rows, 20L)) fail("sleep.csv should have 20 rows")

done <- parsed[[3]]
if (!identical(done$status, "done")) {
  if (identical(done$status, "error")) {
    fail(paste0("analyze errored: ", done$error$message))
  }
  fail("analyze did not complete")
}
if (is.null(done$syntax) || !grepl("t[.]test", done$syntax)) {
  fail("analysis must return the generated t.test code")
}
if (!grepl("extra ~ group", done$syntax)) fail("syntax lost the model formula")

row <- done$results[[1]]$rows[[1]]
expected <- c(t = -1.8608135, df = 18, p = 0.0791867,
              mean1 = 0.75, mean2 = 2.33,
              ci_low = -3.3638740, ci_high = 0.2038740)
for (i in seq_along(expected)) {
  if (abs(as.numeric(row[[i]]) - expected[[i]]) > 1e-4) {
    fail(sprintf("%s: got %.6f, expected %.6f",
                 names(expected)[i], as.numeric(row[[i]]), expected[[i]]))
  }
}

evalr <- parsed[[4]]
if (!identical(evalr$status, "done") || !grepl("20", evalr$output %||% "")) {
  fail("eval nrow(df) should print 20")
}

# correlation: extra versus the group codes (1/2). r is the point-biserial
# of the t-test in the coding direction: r = +0.4017, p = .0792, and the
# t statistic matches the canonical t in magnitude.
corr <- parsed[[5]]
if (!identical(corr$status, "done")) {
  if (identical(corr$status, "error")) {
    fail(paste0("correlation errored: ", corr$error$message))
  }
  fail("correlation did not complete")
}
if (!grepl("cor[.]test", corr$syntax)) fail("correlation syntax missing cor.test")
crow <- corr$results[[1]]$rows[[1]]
cexpected <- c(r = 0.4016626, t = 1.8608135, df = 18, p = 0.0791867,
               ci_low = -0.0496903, ci_high = 0.7167800)
for (ci in seq_along(cexpected)) {
  if (abs(as.numeric(crow[[ci]]) - cexpected[[ci]]) > 1e-4) {
    fail(sprintf("correlation %s: got %.6f, expected %.6f",
                 names(cexpected)[ci], as.numeric(crow[[ci]]), cexpected[[ci]]))
  }
}

# one-way ANOVA on the same two groups: F must equal the squared t of the
# canonical test (F = 3.4626 = (-1.8608)^2), p = .0792, eta-squared = 0.1613.
# Levene (car) and Shapiro-Wilk notes must both be present with values.
anova <- parsed[[6]]
if (!identical(anova$status, "done")) {
  if (identical(anova$status, "error")) {
    fail(paste0("anova errored: ", anova$error$message))
  }
  fail("anova did not complete")
}
if (!grepl("aov", anova$syntax)) fail("anova syntax missing aov")
arow <- anova$results[[1]]$rows[[1]]
aexpected <- c(df = 1, sum_sq = 12.482, mean_sq = 12.482,
               f = 3.4626268, p = 0.0791867)
for (ai in seq_along(aexpected)) {
  if (abs(as.numeric(arow[[ai + 1]]) - aexpected[[ai]]) > 1e-4) {
    fail(sprintf("anova %s: got %.6f, expected %.6f",
                 names(aexpected)[ai], as.numeric(arow[[ai + 1]]),
                 aexpected[[ai]]))
  }
}
eta <- anova$results[[2]]$rows[[1]][[1]]
if (abs(as.numeric(eta) - 0.1613329) > 1e-4) fail("eta-squared wrong")
note_texts <- vapply(anova$results[
  vapply(anova$results, function(b) b$kind == "note", logical(1))],
  function(b) b$text, character(1))
if (!any(grepl("Levene", note_texts)) ||
    !any(grepl("0.624", note_texts))) {
  fail("Levene note missing or wrong")
}
if (!any(grepl("Shapiro-Wilk", note_texts)) ||
    !any(grepl("0.097", note_texts))) {
  fail("Shapiro note missing or wrong")
}

# descriptives by group: hand-checkable values for the sleep data
# (group 1: mean 0.75, sd 1.789, median 0.35; group 2: mean 2.33,
# median 1.75)
desc <- parsed[[8]]
if (!identical(desc$status, "done")) {
  if (identical(desc$status, "error")) {
    fail(paste0("descriptives errored: ", desc$error$message))
  }
  fail("descriptives did not complete")
}
drows <- desc$results[[1]]$rows
if (length(drows) != 2) fail("descriptives by group should give 2 rows")
g1 <- drows[[1]]; g2 <- drows[[2]]
checks <- list(
  list(g1, 2, 0.75, 1.7890097, 0.35, -1.6, 3.7),
  list(g2, 2, 2.33, 2.0022487, 1.75, -0.1, 5.5))
for (chk in checks) {
  row <- chk[[1]]
  # Rows are unnamed JSON arrays now: label, n, missing, mean, sd, median, min, max
  if (abs(as.numeric(row[[2]]) - 10) > 0 || abs(as.numeric(row[[3]]) - 0) > 0 ||
      abs(as.numeric(row[[4]]) - chk[[3]]) > 1e-4 ||
      abs(as.numeric(row[[5]]) - chk[[4]]) > 1e-4 ||
      abs(as.numeric(row[[6]]) - chk[[5]]) > 1e-4 ||
      abs(as.numeric(row[[7]]) - chk[[6]]) > 1e-4 ||
      abs(as.numeric(row[[8]]) - chk[[7]]) > 1e-4) {
    fail(paste0("descriptives row wrong: ", row[[1]]))
  }
}
if (!grepl("sapply", desc$syntax)) fail("descriptives syntax missing sapply")

# frequencies of group: 10 and 10, 50 percent each, cumulative 50/100
freq <- parsed[[9]]
if (!identical(freq$status, "done")) {
  if (identical(freq$status, "error")) {
    fail(paste0("frequencies errored: ", freq$error$message))
  }
  fail("frequencies did not complete")
}
frows <- freq$results[[1]]$rows
if (length(frows) != 2) fail("frequencies should have 2 levels")
if (frows[[1]][[1]] != "1" || abs(as.numeric(frows[[1]][[2]]) - 10) > 0 ||
    abs(as.numeric(frows[[1]][[3]]) - 50) > 1e-4 ||
    abs(as.numeric(frows[[1]][[5]]) - 50) > 1e-4) {
  fail("frequencies level 1 wrong")
}
if (frows[[2]][[1]] != "2" || abs(as.numeric(frows[[2]][[5]]) - 100) > 1e-4) {
  fail("frequencies level 2 wrong")
}

# recode: group codes 1/2 become 11/22 via chained ifelse
rec <- parsed[[14]]
if (!identical(rec$status, "done")) {
  if (identical(rec$status, "error")) {
    fail(paste0("recode errored: ", rec$error$message))
  }
  fail("recode did not complete")
}
if (!grepl("df[[\"group\"]][df[[\"group\"]] == 1] <- 11",
           rec$syntax, fixed = TRUE)) {
  fail(paste0("recode syntax not the eager subset form: ", rec$syntax))
}
# The summary must say what the column became: recoding to quoted values
# coerces the whole column to text, and downstream analyses (mean of a
# text column is NA) hinge on knowing that.
if (!grepl("the column is now numeric", rec$spoken_summary %||% "")) {
  fail(paste0("recode summary lost the column type: ",
              rec$spoken_summary %||% "NULL"))
}

# linear regression on the numeric group code: slope t equals the
# canonical t in magnitude (1.8608), R-squared = 0.1613, and the intercept
# is the mean of group 1 minus one slope (group runs 1 and 2)
reg <- parsed[[7]]
if (!identical(reg$status, "done")) {
  if (identical(reg$status, "error")) {
    fail(paste0("regression errored: ", reg$error$message))
  }
  fail("regression did not complete")
}
if (!grepl("lm", reg$syntax)) fail("regression syntax missing lm")
coefrows <- reg$results[[1]]$rows
if (coefrows[[1]][[1]] != "(Intercept)" ||
    abs(as.numeric(coefrows[[1]][[2]]) - (-0.83)) > 1e-4) {
  fail("intercept estimate wrong")
}
if (coefrows[[2]][[1]] != "group" ||
    abs(as.numeric(coefrows[[2]][[2]]) - 1.58) > 1e-4 ||
    abs(as.numeric(coefrows[[2]][[4]]) - 1.8608135) > 1e-4) {
  fail("slope estimate or t wrong")
}
fitrow <- reg$results[[2]]$rows[[1]]
if (abs(as.numeric(fitrow[[1]]) - 0.1613329) > 1e-4 ||
    abs(as.numeric(fitrow[[3]]) - 3.4626268) > 1e-4) {
  fail("model fit wrong")
}

# chi-square: the 2x2 treatment/outcome fixture (60, 40 / 30, 70) with
# Yates gives X-squared = 16.99, df = 1, p = 3.76e-05 by hand;
# Cramer's V = sqrt(16.99/200) = 0.2914
chi <- parsed[[22]]
if (!identical(chi$status, "done")) {
  if (identical(chi$status, "error")) {
    fail(paste0("chi-square errored: ", chi$error$message))
  }
  fail(paste0("chi-square did not complete: ", chi$status))
}
if (!grepl("chisq[.]test", chi$syntax)) fail("chi syntax missing chisq.test")
if (!grepl("correct = TRUE", chi$syntax)) fail("chi syntax lost Yates correction")
chirow <- chi$results[[1]]$rows[[1]]
chiexpected <- c(x2 = 16.989899, df = 1, p = 3.7579211e-05)
for (ci in seq_along(chiexpected)) {
  if (abs(as.numeric(chirow[[ci]]) - chiexpected[[ci]]) > 1e-4) {
    fail(sprintf("chi-square %s: got %.6g, expected %.6g",
                 names(chiexpected)[ci], as.numeric(chirow[[ci]]),
                 chiexpected[[ci]]))
  }
}
vrow <- chi$results[[2]]$rows[[1]]
if (abs(as.numeric(vrow[[1]]) - 0.2914610) > 1e-4) {
  fail("Cramer's V wrong")
}

for (dbg_i in seq_along(parsed)) {
  cat("DBG", dbg_i, parsed[[dbg_i]]$status, format(parsed[[dbg_i]]$id),
      substr(if (!is.null(parsed[[dbg_i]]$syntax)) parsed[[dbg_i]]$syntax else "", 1, 30), "
")
}
compute <- parsed[[10]]
if (!identical(compute$status, "done")) fail("compute transform failed")
if (!grepl("df$delta <- with(df, abs(extra))", compute$syntax, fixed = TRUE)) {
  fail(paste0("compute syntax is not the clean form: ", compute$syntax))
}
if (!identical(compute$dataset$n_vars, 3L)) fail("compute should add a variable")
if (!identical(compute$dataset$file_name, basename(session)) ||
    !identical(compute$dataset$session_csv, session)) {
  fail("transform responses must keep file_name and session_csv")
}

sorted <- parsed[[11]]
if (!identical(sorted$status, "done")) { if (identical(sorted$status, "error")) fail(paste0("sort errored: ", sorted$error$message)) else fail("sort transform failed") }
if (!grepl("decreasing = TRUE", sorted$syntax)) fail("sort syntax lost decreasing")

filtered <- parsed[[12]]
if (!identical(filtered$status, "done")) fail("filter transform failed")
if (!identical(filtered$dataset$n_rows, 10L)) fail("filter should keep 10 rows")
if (!identical(filtered$dataset$n_vars, 3L)) fail("filter should keep 3 columns")

final <- parsed[[13]]
if (!identical(final$status, "done")) fail("final eval failed")
if (!identical(final$output, "[1] \"10 3 3.7 3.7\"")) {
  fail(paste0("final state wrong: ", final$output %||% "NULL"))
}

# excel import: session csv mirrors the data; sort ran on it
by_id <- function(id) {
  for (p in parsed) if (!is.null(p$id) && p$id == id) return(p)
  NULL
}
xlsx_eval <- by_id(52)
if (is.null(xlsx_eval) || !identical(xlsx_eval$status, "done")) {
  fail("xlsx eval failed")
}
if (!grepl("20 5.5", xlsx_eval$output %||% "")) {
  fail(paste0("xlsx session wrong: ", xlsx_eval$output %||% "NULL"))
}
sav_eval <- by_id(54)
if (is.null(sav_eval) || !identical(sav_eval$status, "done")) {
  fail("sav eval failed")
}
if (!grepl("20", sav_eval$output %||% "")) {
  fail(paste0("sav session wrong: ", sav_eval$output %||% "NULL"))
}

# eval with an explicit dataset handle binds df to THAT dataset, not the
# most recently loaded one. treatment_outcome (handle 4) was loaded last,
# yet mean(df$extra) must answer from sleep (handle 1, post-transform:
# the ten kept extras average 0.75). Without the handle, evals 3/7/52/54
# above still exercise the most-recent fallback.
if (!identical(by_id(1)$dataset$handle, "1") ||
    !identical(by_id(41)$dataset$handle, "4")) {
  fail("dataset handles are not 1 and 4; eval requests 60/61 assume them")
}
eval_sleep <- by_id(60)
if (is.null(eval_sleep) || !identical(eval_sleep$status, "done")) {
  fail("eval with dataset handle 1 did not complete")
}
if (!grepl("0.75", eval_sleep$output %||% "")) {
  fail(paste0("df was not bound to sleep (handle 1): ",
              eval_sleep$output %||% "NULL"))
}
eval_treat <- by_id(61)
if (is.null(eval_treat) || !identical(eval_treat$status, "done")) {
  fail("eval with dataset handle 4 did not complete")
}
if (!grepl("200", eval_treat$output %||% "")) {
  fail(paste0("df was not bound to treatment_outcome (handle 4): ",
              eval_treat$output %||% "NULL"))
}

# Recoding extra to a quoted value coerces the whole column to text; the
# spoken summary must say so (id 62, appended so earlier indices stay
# put, recodes extra 0.7 -> "sleepy").
text_recode <- by_id(62)
if (is.null(text_recode) || !identical(text_recode$status, "done")) {
  fail("text recode did not complete")
}
if (!grepl("the column is now text", text_recode$spoken_summary %||% "")) {
  fail(paste0("text recode summary wrong: ",
              text_recode$spoken_summary %||% "NULL"))
}

# save round trips: the edited sleep dataset (handle 1: 10 rows, 3 vars)
# writes back out in both Excel and SPSS formats and reloads identically.
for (id in c(63, 66)) {
  saved <- by_id(id)
  if (is.null(saved) || !identical(saved$status, "done")) {
    fail(paste0("save request ", id, " did not complete"))
  }
  if (!grepl("^Saved ", saved$spoken_summary %||% "")) {
    fail(paste0("save request ", id, " summary wrong: ",
                saved$spoken_summary %||% "NULL"))
  }
}
for (pair in list(c(64, 65), c(67, 68))) {
  reloaded <- by_id(pair[1])
  if (is.null(reloaded) || !identical(reloaded$status, "dataset")) {
    fail(paste0("reload after save (request ", pair[1], ") failed"))
  }
  if (!identical(reloaded$dataset$n_rows, 10L) ||
      !identical(reloaded$dataset$n_vars, 3L)) {
    fail(paste0("saved round trip (request ", pair[1],
                ") lost rows or columns"))
  }
  evaled <- by_id(pair[2])
  if (is.null(evaled) || !grepl("^\\[1\\] 10", evaled$output %||% "")) {
    fail(paste0("post-save eval (request ", pair[2], ") wrong: ",
                evaled$output %||% "NULL"))
  }
}

# graphs: data-first plots on the edited dataset (delta is numeric; group
# is a single 11 category after the filter and recode above)
hist_resp <- by_id(69)
if (is.null(hist_resp) || !identical(hist_resp$status, "done")) {
  fail("histogram plot did not complete")
}
if (!grepl("hist\\(df\\$delta", hist_resp$syntax %||% "")) {
  fail(paste0("histogram syntax wrong: ", hist_resp$syntax %||% "NULL"))
}
bins_rows <- NULL
hist_png <- NULL
for (blk in hist_resp$results) {
  if (identical(blk$kind, "table")) bins_rows <- blk$rows
  if (identical(blk$kind, "note")) hist_png <- sub("^Image saved to ", "", blk$text)
}
if (is.null(bins_rows) || length(bins_rows) < 2) fail("histogram has no bins")
if (is.null(hist_png) || !file.exists(hist_png)) fail("histogram png missing")
total <- sum(sapply(bins_rows, function(r) as.numeric(r[[3]])))
if (!identical(total, 10)) fail(paste0("histogram bins do not sum to 10: ", total))

box_resp <- by_id(70)
if (is.null(box_resp) || !identical(box_resp$status, "done")) {
  fail("boxplot plot did not complete")
}
box_rows <- NULL
box_png <- NULL
for (blk in box_resp$results) {
  if (identical(blk$kind, "table")) box_rows <- blk$rows
  if (identical(blk$kind, "note")) box_png <- sub("^Image saved to ", "", blk$text)
}
if (is.null(box_rows) || length(box_rows) != 5) fail("boxplot summary needs 5 rows")
expected <- c(0, 0.2, 1.0, 2.0, 3.7)   # fivenum of the kept |extra| values
for (i in seq_along(expected)) {
  got <- as.numeric(box_rows[[i]][[2]])
  if (abs(got - expected[i]) > 1e-4) {
    fail(sprintf("boxplot %s: got %.4g, expected %.4g",
                 box_rows[[i]][[1]], got, expected[i]))
  }
}
if (is.null(box_png) || !file.exists(box_png)) fail("boxplot png missing")

bar_resp <- by_id(71)
if (is.null(bar_resp) || !identical(bar_resp$status, "done")) {
  fail("bar plot did not complete")
}
bar_rows <- NULL
bar_png <- NULL
for (blk in bar_resp$results) {
  if (identical(blk$kind, "table")) bar_rows <- blk$rows
  if (identical(blk$kind, "note")) bar_png <- sub("^Image saved to ", "", blk$text)
}
if (is.null(bar_rows) || length(bar_rows) != 1) fail("bar plot should have 1 category")
if (!identical(bar_rows[[1]][[1]], "11") || !identical(bar_rows[[1]][[2]], 10L)) {
  fail("bar plot counts wrong")
}
if (is.null(bar_png) || !file.exists(bar_png)) fail("bar plot png missing")

cat("GOLDEN TESTS PASSED:", length(parsed),
    "responses verified against canonical sleep-data values and transform semantics\n")
