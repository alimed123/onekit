type Listener = (paths: string[]) => void;

let listener: Listener | null = null;

export function setDropListener(next: Listener | null) {
  listener = next;
}

export function dispatchDrop(paths: string[]) {
  listener?.(paths);
}
