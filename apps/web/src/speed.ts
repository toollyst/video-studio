import { measurePage } from "@kopfkino/editor/speed";

const page = document.getElementById("speed");
if (page) measurePage(page);
