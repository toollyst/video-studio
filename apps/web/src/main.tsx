import { Editor } from "@kopfkino/editor";
import { StrictMode } from "react";
import { createRoot } from "react-dom/client";

const app = document.getElementById("app");
if (app) {
  createRoot(app).render(
    <StrictMode>
      <Editor />
    </StrictMode>,
  );
}
