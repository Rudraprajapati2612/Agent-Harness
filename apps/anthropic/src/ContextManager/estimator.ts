import { GATEWAY, MODEL } from "./config";
// Least-squares prior from all 46 December 29 requests. Keep a bounded
// rolling correction per task so a single unusual payload cannot dominate.
export class Estimator {
  readonly route = GATEWAY + "#" + MODEL;
  readonly overhead = 728;
  private ratios: number[] = [];
  private errors: number[] = [];
  get factor() {
    const sorted = [...this.ratios].sort((a, b) => a - b);
    const prior = 1.111;
    return sorted.length < 3
      ? prior
      : (prior * 2 +
          sorted[Math.floor(sorted.length * 0.65)]! * sorted.length) /
          (2 + sorted.length);
  }
  estimate(raw: number) {
    return Math.ceil(this.overhead + raw * this.factor);
  }
  observe(raw: number, actual: number) {
    if (raw <= 0 || actual <= 0) return;
    this.errors.push((actual - this.estimate(raw)) / actual);
    this.ratios.push(
      Math.max(0.85, Math.min(1.6, (actual - this.overhead) / raw)),
    );
    if (this.ratios.length > 24) {
      this.ratios.shift();
      this.errors.shift();
    }
  }
  snapshot() {
    const errors = this.errors.map(Math.abs).sort((a, b) => a - b);
    return {
      factor: this.factor,
      overhead: this.overhead,
      ratios: [...this.ratios],
      p95: errors[Math.ceil(errors.length * 0.95) - 1],
    };
  }
}
