// Sends how far the pointer has gone to Rust, one call at a time: what comes while a call is
// on its way is added up and sent in the next one, so that a fast drag never queues calls.
// No DOM, no Tauri imports.

export class Coalescer {
  private dx = 0;
  private dy = 0;
  private busy = false;

  constructor(private readonly send: (dx: number, dy: number) => Promise<unknown>) {}

  add(dx: number, dy: number): void {
    this.dx += dx;
    this.dy += dy;
    this.flush();
  }

  private flush(): void {
    if (this.busy || (this.dx === 0 && this.dy === 0)) return;
    const { dx, dy } = this;
    this.dx = this.dy = 0;
    this.busy = true;
    void this.send(dx, dy)
      .catch(() => {})
      .finally(() => {
        this.busy = false;
        this.flush();
      });
  }
}
