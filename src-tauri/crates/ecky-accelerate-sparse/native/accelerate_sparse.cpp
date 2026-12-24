#include <Accelerate/Accelerate.h>
#include <chrono>
#include <cstring>
#include <limits>
#include <mutex>

extern "C" {
struct EckyAccelerateSolveEvidence { int status; double factor_ms; double solve_ms; };

EckyAccelerateSolveEvidence ecky_accelerate_sparse_solve(
    int dimension, long nonzero_count, const int *rows, const int *columns,
    const double *values, int rhs_count, const double *rhs, double *solution) {
  EckyAccelerateSolveEvidence evidence{-4, 0.0, 0.0};
  if (dimension <= 0 || nonzero_count <= 0 || rhs_count <= 0 ||
      !rows || !columns || !values || !rhs || !solution) return evidence;
  const auto row_count = static_cast<std::size_t>(dimension);
  const auto column_count = static_cast<std::size_t>(rhs_count);
  if (row_count > std::numeric_limits<std::size_t>::max() / sizeof(double) / column_count) {
    return evidence;
  }
  const std::size_t rhs_bytes = row_count * column_count * sizeof(double);
  if (__builtin_available(macOS 15.0, *)) {
    static std::once_flag threading_once;
    static bool threading_configured = false;
    try {
      std::call_once(threading_once, [] {
        if (__builtin_available(macOS 15.0, *)) {
          threading_configured = BLASSetThreading(BLAS_THREADING_MULTI_THREADED) == 0;
        }
      });
    } catch (...) {
      return evidence;
    }
    if (!threading_configured) return evidence;
  }
  SparseAttributes_t attributes{};
  attributes.kind = SparseSymmetric;
  attributes.triangle = SparseUpperTriangle;
  SparseMatrix_Double matrix = SparseConvertFromCoordinate(
      dimension, dimension, nonzero_count, 1, attributes, rows, columns, values);
  auto started = std::chrono::steady_clock::now();
  SparseOpaqueFactorization_Double factor = SparseFactor(SparseFactorizationCholesky, matrix);
  evidence.factor_ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - started).count();
  if (factor.status != SparseStatusOK) {
    evidence.status = factor.status;
    SparseCleanup(factor);
    SparseCleanup(matrix);
    return evidence;
  }
  std::memcpy(solution, rhs, rhs_bytes);
  DenseMatrix_Double dense{dimension, rhs_count, dimension, {}, solution};
  started = std::chrono::steady_clock::now();
  SparseSolve(factor, dense);
  evidence.solve_ms = std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - started).count();
  evidence.status = factor.status;
  SparseCleanup(factor);
  SparseCleanup(matrix);
  return evidence;
}
}
