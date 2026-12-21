const REPO = "Letrung623/Self_Manager";
const RELEASES_PAGE = `https://github.com/${REPO}/releases/latest`;
const DOWNLOAD_HOST = "https://github.com/";

const $ = (selector) => document.querySelector(selector);
let toastTimer;

function toast(message) {
  const el = $("#toast");
  el.textContent = message;
  el.hidden = false;
  clearTimeout(toastTimer);
  toastTimer = setTimeout(() => { el.hidden = true; }, 2300);
}

function megabytes(bytes) {
  return `${(bytes / 1024 / 1024).toFixed(1).replace(".", ",")} MB`;
}

function showAsset(id, version, asset, missingLabel) {
  const button = $(`#${id}-download`);
  if (asset && asset.browser_download_url.startsWith(DOWNLOAD_HOST)) {
    button.href = asset.browser_download_url;
    $(`#${id}-meta`).textContent = `${version} · ${megabytes(asset.size)}`;
    return;
  }
  button.href = RELEASES_PAGE;
  button.dataset.missing = "true";
  $(`#${id}-meta`).textContent = `${version} · Chưa có tệp cài`;
  $(`#${id}-label`).textContent = missingLabel;
}

async function loadRelease() {
  try {
    const response = await fetch(`https://api.github.com/repos/${REPO}/releases/latest`, {
      headers: { Accept: "application/vnd.github+json" },
    });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const release = await response.json();
    const version = release.tag_name;
    const assets = release.assets || [];
    const header = $("#header-version");
    header.textContent = version;
    header.hidden = false;
    showAsset("win", version, assets.find((a) => /\.exe$/i.test(a.name)), "Bản Windows sắp có");
    showAsset("apk", version, assets.find((a) => /\.apk$/i.test(a.name)), "Bản Android sắp có");
  } catch {
    for (const id of ["win", "apk"]) {
      $(`#${id}-meta`).textContent = "Bấm để mở trang tải trên GitHub";
    }
  }
}

function setTheme(theme) {
  document.documentElement.dataset.theme = theme;
  $("#moon").toggleAttribute("hidden", theme === "dark");
  $("#sun").toggleAttribute("hidden", theme !== "dark");
  document.querySelector('meta[name="theme-color"]').content = theme === "dark" ? "#141B1C" : "#FFFBF2";
  try { localStorage.setItem("sm_theme", theme); } catch {}
}

let initialTheme = "light";
try {
  initialTheme = localStorage.getItem("sm_theme") ||
    (matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light");
} catch {}
setTheme(initialTheme);

$("#theme-toggle").addEventListener("click", () => {
  setTheme(document.documentElement.dataset.theme === "dark" ? "light" : "dark");
});

for (const id of ["win", "apk"]) {
  $(`#${id}-download`).addEventListener("click", (event) => {
    if (event.currentTarget.dataset.missing === "true") toast("Bản này chưa có tệp cài, đang mở trang GitHub");
  });
}

loadRelease();
