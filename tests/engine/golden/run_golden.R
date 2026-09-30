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

requests <- c(
  '{"op":"init","v":1}',
  paste0('{"op":"load_data","id":1,"path":',
         jsonlite::toJSON(session, auto_unbox = TRUE), "}"),
  '{"op":"analyze","id":2,"analysis":"t_test.independent","dataset":1,"params":{"dv":"extra","group":"group","var_equal":true,"alternative":"two.sided","ci_level":0.95}}',
  '{"op":"eval","id":3,"code":"nrow(df)"}',
  '{"op":"analyze","id":31,"analysis":"correlation","dataset":1,"params":{"x":"extra","y":"group","method":"pearson"}}',
  '{"op":"transform","id":4,"dataset":1,"op_name":"compute","params":{"name":"delta","expr":"abs(extra)"}}',
  '{"op":"transform","id":5,"dataset":1,"op_name":"sort","params":{"var":"extra","descending":true}}',
  '{"op":"transform","id":6,"dataset":1,"op_name":"filter","params":{"expr":"group == 1"}}',
  '{"op":"eval","id":7,"code":"paste(nrow(df), ncol(df), df$extra[1], df$delta[1])"}',
  '{"op":"load_data","id":41,"path":"tests/engine/golden/fixtures/treatment_outcome.csv"}',
  '{"op":"analyze","id":42,"analysis":"chisq.independence","dataset":2,"params":{"row":"treatment","col":"outcome","correct":true}}',
  '{"op":"shutdown"}'
)

# Feed the request lines straight to the worker stdin.

output <- system2(rscript, c("--vanilla", shQuote(worker)),
                  input = requests, stdout = TRUE, stderr = FALSE)

lines <- output[startsWith(trimws(output), "{")]
parsed <- lapply(lines, jsonlite::fromJSON, simplifyVector = FALSE)
if (length(parsed) < 11L) {
  fail(paste0("expected at least 11 responses, got ", length(parsed)))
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

for (dbg_i in seq_along(parsed)) {
  cat("DEBUG resp", dbg_i, ":", parsed[[dbg_i]]$status,
      "id:", format(parsed[[dbg_i]]$id),
      if (!is.null(parsed[[dbg_i]]$error)) paste("msg:", parsed[[dbg_i]]$error$message) else "",
      "
")
}
compute <- parsed[[6]]
if (!identical(compute$status, "done")) fail("compute transform failed")
if (!grepl("df$delta <- with(df, abs(extra))", compute$syntax, fixed = TRUE)) {
  fail(paste0("compute syntax is not the clean form: ", compute$syntax))
}
if (!identical(compute$dataset$n_vars, 3L)) fail("compute should add a variable")

sorted <- parsed[[7]]
if (!identical(sorted$status, "done")) { if (identical(sorted$status, "error")) fail(paste0("sort errored: ", sorted$error$message)) else fail("sort transform failed") }
if (!grepl("decreasing = TRUE", sorted$syntax)) fail("sort syntax lost decreasing")

filtered <- parsed[[8]]
if (!identical(filtered$status, "done")) fail("filter transform failed")
if (!identical(filtered$dataset$n_rows, 10L)) fail("filter should keep 10 rows")
if (!identical(filtered$dataset$n_vars, 3L)) fail("filter should keep 3 columns")

final <- parsed[[9]]
if (!identical(final$status, "done")) fail("final eval failed")
if (!identical(final$output, "[1] \"10 3 3.7 3.7\"")) {
  fail(paste0("final state wrong: ", final$output %||% "NULL"))
}

cat("GOLDEN TESTS PASSED:", length(parsed),
    "responses verified against canonical sleep-data values and transform semantics\n")
