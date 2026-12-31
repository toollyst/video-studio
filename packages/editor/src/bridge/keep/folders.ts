// The folder on the computer of the visitor that a project was saved in last. Only the browser can
// say which one that is, so it is kept as what the browser gave. Whoever opens it again has to be
// asked by the browser first, and that only after something was pressed.

/** So long to wait for a browser that does not answer, in milliseconds. Nothing hangs on it. */
const LATE = 2000;
const ALL = "folders";
const LAST = "last";

/** Keeps this one, and no other any more. Not every browser can. */
export async function keepFolder(folder: FileSystemDirectoryHandle): Promise<void> {
  await inTable("readwrite", (all) => all.put(folder, LAST));
}

/** The one that was kept, when it has this name. */
export async function keptFolder(name: string): Promise<FileSystemDirectoryHandle | undefined> {
  const kept = await inTable("readonly", (all) => all.get(LAST)).catch(() => undefined);
  return kept instanceof FileSystemDirectoryHandle && kept.name === name ? kept : undefined;
}

function inTable(mode: IDBTransactionMode, does: (all: IDBObjectStore) => IDBRequest) {
  return new Promise<unknown>((done, no) => {
    setTimeout(() => no(new Error("the browser does not answer")), LATE);
    const opens = indexedDB.open("kino", 1);
    opens.onupgradeneeded = () => opens.result.createObjectStore(ALL);
    opens.onerror = () => no(opens.error);
    opens.onsuccess = () => {
      try {
        const turn = opens.result.transaction(ALL, mode);
        const said = does(turn.objectStore(ALL));
        turn.oncomplete = () => done(said.result);
        turn.onabort = () => no(turn.error);
      } catch (error) {
        no(error);
      }
      // It closes when all of that is done.
      opens.result.close();
    };
  });
}
