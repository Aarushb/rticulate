# Golden-file test runner for the R worker.
`%||%` <- function(a, b) if (is.null(a)) b else a
#
# Feeds a scripted request sequence to the worker over stdin, then asserts
# the t-test response against the canonical Cushny & Peebles sleep-data
# values (the same numbers R's own ?sleep documentation publishes for the
# equal-variance test): t = -1.8608, df = 18, p = .07919, means 0.75 and
# 2.33, CI [-3.3649, 0.2049].
#
# Run from the repository root:
#   tools/R/app/bin/x64/Rscript.exe tests/engine/golden/run_golden.R

args_ok <- file.exists("r/worker/worker.R") &&
            file.exists("tests/engine/golden/fixtures/sleep.csv")
if (!args_ok) {
  stop("run from the repository root: Rscript tests/engine/golden/run_golden.R")
}

worker <- "r/worker/worker.R"
rscript <- file.path(R.home("bin"), "Rscript")

requests <- c(
  '{"op":"init","v":1}',
  '{"op":"load_data","id":1,"path":"tests/engine/golden/fixtures/sleep.csv"}',
  '{"op":"analyze","id":2,"analysis":"t_test.independent","dataset":1,',
  '{"op":"eval","id":3,"code":"nrow(df)"}',
  '{"op":"shutdown"}'
)
# The analyze line is long; assemble it properly instead of splitting.
requests[3] <- sprintf(
  '{"op":"analyze","id":2,"analysis":"t_test.independent","dataset":1,"params":{"dv":"extra","group":"group","var_equal":true,"alternative":"two.sided","ci_level":0.95}}')

output <- system2(rscript, c("--vanilla", shQuote(worker)),
                  stdin = "tests/engine/golden/fixtures/requests.ndjson",
                  stdout = TRUE, stderr = FALSE)

lines <- output[nzchar(trimws(output)) &
                grepl("^\\{", trimws(output))]
parsed <- lapply(lines, jsonlite::fromJSON, simplifyVector = FALSE)

fail <- function(msg) stop("GOLDEN TEST FAILED: ", msg, call. = FALSE)

init <- parsed[[1]]
if (!identical(init$status, "init_ok")) fail("first response is not init_ok")
if (!grepl("^4\\.", init$engine$r)) fail("unexpected R version")

dataset <- parsed[[2]]
if (!identical(dataset$status, "dataset")) fail("expected dataset response")
if (!identical(dataset$dataset$n_rows, 20L)) fail("sleep.csv should have 20 rows")

done <- parsed[[3]]
if (!identical(done$status, "done")) fail("analyze did not complete")
if (is.null(done$syntax) || !grepl("t\\.test", done$syntax)) {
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
if (!identical(evalr$status, "done") ||
    !grepl("20", evalr$output %||% "")) {
  fail("eval nrow(df) should print 20")
}

cat("GOLDEN TESTS PASSED:", length(parsed), "responses verified against",
    "canonical sleep-data values\n")
