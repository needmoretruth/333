// The theme: the reader's system until they choose with the switch in the header, then their
// choice, kept on this device. Loaded in the head, before anything is painted, so a page never
// flashes the other theme. Scripts that draw (the graph, the story, the vigil) hear a
// "333-theme" event whenever what is shown changes.
(function () {
  var KEY = "333-theme";
  var GROUND = { light: "#ffffff", dark: "#161412" };
  var root = document.documentElement;
  var system = matchMedia("(prefers-color-scheme: dark)");
  var chosen = null;
  try {
    chosen = localStorage.getItem(KEY);
  } catch (e) {
    // Storage refused (a private window): the system decides.
  }
  if (chosen === "light" || chosen === "dark") root.setAttribute("data-theme", chosen);

  function dark() {
    var set = root.getAttribute("data-theme");
    return set ? set === "dark" : system.matches;
  }
  function paintBar() {
    var set = root.getAttribute("data-theme");
    var metas = document.querySelectorAll('meta[name="theme-color"]');
    for (var i = 0; i < metas.length; i++) {
      var own = metas[i].getAttribute("media") || "";
      metas[i].setAttribute("content", set ? GROUND[set] : own.indexOf("dark") >= 0 ? GROUND.dark : GROUND.light);
    }
  }
  function told() {
    paintBar();
    document.dispatchEvent(new CustomEvent("333-theme", { detail: { dark: dark() } }));
  }
  system.addEventListener("change", told);
  document.addEventListener("DOMContentLoaded", paintBar);
  document.addEventListener("click", function (e) {
    var button = e.target.closest && e.target.closest("[data-theme-switch]");
    if (!button) return;
    var next = dark() ? "light" : "dark";
    try {
      // Choosing what the system already shows hands the choice back to the system.
      if ((next === "dark") === system.matches) {
        root.removeAttribute("data-theme");
        localStorage.removeItem(KEY);
      } else {
        root.setAttribute("data-theme", next);
        localStorage.setItem(KEY, next);
      }
    } catch (err) {
      root.setAttribute("data-theme", next);
    }
    told();
  });
})();
