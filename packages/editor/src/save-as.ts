/** Puts a file where the browser puts what is downloaded. */
export function saveAs(file: Blob, name: string): void {
  const link = document.createElement("a");
  link.href = URL.createObjectURL(file);
  link.download = name;
  link.click();
  // The browser still reads it when this is over.
  setTimeout(() => URL.revokeObjectURL(link.href), 60_000);
}
