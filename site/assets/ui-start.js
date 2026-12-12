// Starts the shared look's behaviour once on every page: the language menu, tabs, the
// phone's row of pages scrolled to the page being read. Loading ui/behave.js alone only
// defines it.
const { behave } = await import(`./ui/behave.js${new URL(import.meta.url).search}`);
behave();
