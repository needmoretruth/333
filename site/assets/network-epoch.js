// The running epoch at the foot of the network page's stage: 333 ticks, one for each minute of
// the epoch on the main network, the minutes gone in ink, the minute now in the seal's colour
// and taller, those to come in a hairline grey; every 33rd minute a little longer, so the
// epoch's length reads like a ruler. The words "ends in ..." stand under the minute now.
// Drawn again only when the minute, the words, the size or the colours change.

const canvas = document.querySelector(".comb");
const label = document.querySelector(".epoch-run .now");
const ctx = canvas ? canvas.getContext("2d") : null;
let last = "";

/** Draw for `net` (the site node's observation: `net` seconds an epoch, `epoch_ends` in ms). */
export function draw(net, c) {
  if (!ctx || !net || !net.net || !net.epoch_ends) return;
  // Always 333 ticks: a minute each on the main network, the same share of a shorter epoch on
  // a test network, so the ruler reads the same everywhere.
  const minutes = 333;
  const left = Math.max(0, net.epoch_ends - Date.now()) / 1000;
  const gone = Math.max(0, Math.min(minutes - 1, Math.floor(minutes * (1 - left / net.net))));
  const box = canvas.getBoundingClientRect();
  const words = label ? label.offsetWidth : 0;
  const key = [minutes, gone, box.width, box.height, c.ink, c.seal, words].join();
  if (key === last || box.width === 0) return;
  last = key;
  const ratio = Math.min(devicePixelRatio || 1, 2);
  canvas.width = Math.round(box.width * ratio);
  canvas.height = Math.round(box.height * ratio);
  ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
  ctx.clearRect(0, 0, box.width, box.height);
  const step = box.width / minutes;
  // On a narrow screen the ticks would touch: then every third minute gets one.
  const every = step < 2.5 ? 3 : 1;
  const base = box.height;
  for (let m = 0; m < minutes; m += every) {
    const x = Math.round(m * step + step / 2) + 0.5;
    const long = m % 33 === 0;
    ctx.strokeStyle = m < gone ? c.ink : c["rule-strong"];
    ctx.lineWidth = 1;
    ctx.beginPath();
    ctx.moveTo(x, base);
    ctx.lineTo(x, base - (long ? 18 : 10));
    ctx.stroke();
  }
  const x = Math.round(gone * step + step / 2);
  ctx.fillStyle = c.seal;
  ctx.fillRect(x - 1, 0, 3, base);
  // Under the minute now, and never past an end of the ruler.
  if (label) label.style.left = `${Math.max(0, Math.min(box.width - words, x - words / 2)) + canvas.offsetLeft}px`;
}
