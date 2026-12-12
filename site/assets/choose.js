// What the visitor picks on any page: a language, which the server remembers through one
// cookie so `/` opens in it next time, and on a Mac the Intel file where the browser can
// tell that the Mac has an Intel chip.

const YEAR = 365 * 24 * 60 * 60;

/** Remember `tag` as the language the visitor picked. */
function pick(tag) {
  const secure = location.protocol === "https:" ? "; secure" : "";
  document.cookie = `lang=${encodeURIComponent(tag)}; path=/; max-age=${YEAR}; samesite=lax${secure}`;
}

document.addEventListener("click", (e) => {
  const link = e.target.closest && e.target.closest(".langs a[hreflang], .offer a[hreflang]");
  if (link) pick(link.getAttribute("hreflang"));
});

// The offer under the header: closing it keeps the page's language.
const offer = document.querySelector(".offer");
const close = offer && offer.querySelector("[data-offer-close]");
if (close) {
  close.hidden = false;
  close.addEventListener("click", () => {
    pick(document.documentElement.lang);
    offer.remove();
  });
}

// Every browser on a Mac says "Intel Mac OS X". Chromium can say which chip it is on;
// other browsers sometimes name the graphics, which is Intel or AMD only on an Intel Mac.
async function intelMac() {
  const data = navigator.userAgentData;
  if (data && data.getHighEntropyValues) {
    try {
      const { architecture } = await data.getHighEntropyValues(["architecture"]);
      if (architecture) return architecture === "x86";
    } catch {
      // Not told: look at the graphics below.
    }
  }
  try {
    const gl = document.createElement("canvas").getContext("webgl");
    const info = gl && gl.getExtension("WEBGL_debug_renderer_info");
    const renderer = info ? String(gl.getParameter(info.UNMASKED_RENDERER_WEBGL)) : "";
    return /Intel|AMD|Radeon/i.test(renderer);
  } catch {
    return false;
  }
}

/** Swap an element's `data-mac-swap` value with its link, or with its text. */
function swap(element) {
  const other = element.getAttribute("data-mac-swap");
  if (element.hasAttribute("href")) {
    element.setAttribute("data-mac-swap", element.getAttribute("href"));
    element.setAttribute("href", other);
    const text = element.getAttribute("data-mac-text");
    if (text !== null) {
      element.setAttribute("data-mac-text", element.textContent);
      element.textContent = text;
    }
  } else {
    element.setAttribute("data-mac-swap", element.textContent);
    element.textContent = other;
  }
}

const mac = document.querySelectorAll("[data-mac-swap]");
if (mac.length && (await intelMac())) mac.forEach(swap);

// Linux: the download button of one Linux opens its install row and folds the others.
document.addEventListener("click", (e) => {
  const button = e.target.closest && e.target.closest(".get-choices [data-distro]");
  if (!button) return;
  const which = button.getAttribute("data-distro");
  for (const row of document.querySelectorAll("details[data-distro]")) row.open = row.getAttribute("data-distro") === which;
});
