// Sends how far the pointer has gone to Rust, one call at a time: what comes while a call is
// on its way is added up and sent in the next one, so that a fast drag never queues calls.
// `finish` says the drag is over; it is sent with the last movement (or alone), after the calls
// before it. No DOM, no Tauri imports.

export class Coalescer {
  private dx = 0;
  private dy = 0;
  private done = false;
  private busy = false;

  constructor(private readonly send: (dx: number, dy: number, last: boolean) => Promise<unknown>) {}

  add(dx: number, dy: number): void {
    this.dx += dx;
    this.dy += dy;
    this.flush();
  }

  /** The pointer was let go. */
  finish(): void {
    this.done = true;
    this.flush();
  }

  private flush(): void {
    if (this.busy || (this.dx === 0 && this.dy === 0 && !this.done)) return;
    const { dx, dy, done } = this;
    this.dx = this.dy = 0;
    this.done = false;
    this.busy = true;
    void this.send(dx, dy, done)
      .catch(() => {})
      .finally(() => {
        this.busy = false;
        this.flush();
      });
  }
}
