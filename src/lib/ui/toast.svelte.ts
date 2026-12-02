export type ToastTone = "info" | "success" | "gentle";

export interface ToastItem {
  id: number;
  message: string;
  tone: ToastTone;
}

class ToastStore {
  items = $state<ToastItem[]>([]);
  private nextId = 1;

  push(message: string, tone: ToastTone = "info", durationMs = 4000): number {
    const id = this.nextId++;
    this.items = [...this.items, { id, message, tone }];

    if (durationMs > 0 && typeof window !== "undefined") {
      window.setTimeout(() => {
        this.dismiss(id);
      }, durationMs);
    }

    return id;
  }

  dismiss(id: number): void {
    this.items = this.items.filter((item) => item.id !== id);
  }

  clear(): void {
    this.items = [];
  }
}

export const toastStore = new ToastStore();
