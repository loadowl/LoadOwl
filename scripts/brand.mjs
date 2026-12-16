// Regenerate the checked-in artwork with Node 22.2+ and no packages.
import { mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { crc32, deflateSync } from "node:zlib";

const root = new URL("../assets/brand/", import.meta.url);
const check = process.argv.includes("--check");
if (!check) mkdirSync(new URL("icons/", root), { recursive: true });
function save(name, data) {
  const file = new URL(name, root);
  if (!check) return writeFileSync(file, data);
  const actual = readFileSync(file);
  if (typeof data === "string" ? actual.toString().replaceAll("\r\n", "\n") !== data : !actual.equals(data))
    throw Error("Outdated asset: " + name);
}

const navy = "#080F27", ivory = "#FFF6E2", amber = "#FFAA00", slate = "#64748B";
save("palette.json", JSON.stringify({ midnightNavy: navy, owlAmber: amber, warmIvory: ivory, slate }, null, 2) + "\n");

// # body, + pupil, . transparent. The eyes and beak are cutouts.
const owl = [
  "..##........##..",
  "..###......###..",
  "...##########...",
  "..############..",
  "..##...##...##..",
  "..##.+.##.+.##..",
  "..##...##...##..",
  "..#####..#####..",
  ".##############.",
  "################",
  "################",
  "##.##########.##",
  ".#.##########.#.",
  "....########....",
  "................",
  "....##....##....",
];
// Preserve one-pixel pupils, feet and wing gaps in the 16 px tile.
const small = [
  ".##........##.",
  ".###......###.",
  "..##########..",
  ".############.",
  ".##...##...##.",
  ".##.+.##.+.##.",
  ".##...##...##.",
  ".#####..#####.",
  "##############",
  "##############",
  "##.########.##",
  ".#..######..#.",
  "..............",
  "...##....##...",
];

function path(token) {
  return owl.flatMap((row, y) => Array.from(row.matchAll(token), ({index: x, 0: run}) =>
    `M${x} ${y}h${run.length}v1H${x}Z`)).join("");
}
function symbol(ink, eye) {
  return `<g shape-rendering="crispEdges">
    <path fill="${ink}" d="${path(/#+/g)}"/>
    <path fill="${eye}" d="${path(/\+/g)}"/>
  </g>`;
}
function svg(name, w, h, body) {
  save(name + ".svg", `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" width="${w}" height="${h}" role="img" aria-label="LoadOwl">
  ${body}
</svg>\n`);
}

// Original lettering, outlined to keep every platform independent of installed fonts.
const lettering = `<path fill-rule="evenodd" d="
  M0 0H17V49H45V64H0Z
  M73 14A25.5 25.5 0 1 0 73 65A25.5 25.5 0 1 0 73 14
  M73 27A10 12.5 0 1 0 73 52A10 12.5 0 1 0 73 27
  M104 20Q113 14 126 14Q149 14 149 35V64H134V59Q129 65 119 65Q102 65 102 50Q102 34 124 34H133Q133 26 124 26Q116 26 109 31Z
  M133 43H125Q117 43 117 49Q117 54 124 54Q133 54 133 45Z
  M190 -2H206V64H191V58Q186 65 177 65C147 65 147 14 177 14Q185 14 190 20Z
  M181 27A10 12.5 0 1 0 181 52A10 12.5 0 1 0 181 27
  M246 -1A33 33 0 1 0 246 65A33 33 0 1 0 246 -1
  M246 14A16 18 0 1 0 246 50A16 18 0 1 0 246 14
  M280 15H296L305 44L314 15H327L336 44L345 15H360L343 64H328L320 39L312 64H297Z
  M365 -2H381V64H365Z"/>`;
for (const [surface, ink] of [["dark", ivory], ["light", navy]]) {
  svg("owl-on-" + surface, 256, 256, `<g transform="scale(16)">${symbol(ink, amber)}</g>`);
  svg("mono-on-" + surface, 256, 256, `<g transform="scale(16)">${symbol(ink, ink)}</g>`);
  svg("wordmark-on-" + surface, 504, 96, `<g transform="scale(6)">${symbol(ink, amber)}</g>
  <g fill="${ink}" transform="translate(122 16)">${lettering}</g>`);
}
svg("app", 256, 256, `<rect width="256" height="256" rx="48" fill="${navy}"/>
  <g transform="translate(24 24) scale(13)">${symbol(ivory, amber)}</g>`);

// RGBA PNGs with whole-pixel edges on the owl. Only the tile corners use coverage.
function u32(n) {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(n);
  return b;
}
function chunk(type, ...payload) {
  const b = Buffer.concat([Buffer.from(type), ...payload]);
  return Buffer.concat([u32(b.length - 4), b, u32(crc32(b))]);
}
function render(size, span, ink, eye, tile = false) {
  const grid = size === 16 ? small : owl;
  const offset = (size - span) / 2;
  const index = i => Math.floor((i - offset + 0.5) * grid.length / span);
  const stride = size * 4 + 1;
  const pixels = Buffer.alloc(size * stride);
  const radius = size * 3 / 16;
  const edge = i => Math.max(0, radius - Math.min(i + 0.5, size - i - 0.5));
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) {
    const mark = grid[index(y)]?.[index(x)];
    const color = mark === "#" ? ink : mark === "+" ? eye : tile ? navy : null;
    if (!color) continue;
    const i = y * stride + 1 + x * 4;
    pixels.writeUIntBE(parseInt(color.slice(1), 16), i, 3);
    const coverage = radius + 0.5 - Math.hypot(edge(x), edge(y));
    pixels[i + 3] = tile ? Math.round(255 * Math.min(1, Math.max(0, coverage))) : 255;
  }
  return Buffer.concat([Buffer.from("89504e470d0a1a0a", "hex"),
    chunk("IHDR", u32(size), u32(size), Buffer.from([8, 6, 0, 0, 0])),
    chunk("IDAT", deflateSync(pixels, {level: 9})), chunk("IEND")]);
}

for (const [surface, ink] of [["dark", ivory], ["light", navy]]) {
  save("owl-on-" + surface + ".png", render(512, 512, ink, amber));
  save("mono-on-" + surface + ".png", render(512, 512, ink, ink));
}

// Windows ICO directory followed by its PNG frames. Zero encodes 256 px.
const sizes = [[16,14], [20,16], [24,20], [32,26], [40,32], [48,40], [64,52], [256,208]];
const header = Buffer.alloc(6 + sizes.length * 16);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(sizes.length, 4);
let offset = header.length;
const frames = sizes.map(([size, span], n) => {
  const frame = render(size, span, ivory, amber, true);
  save(`icons/${size}.png`, frame);
  const i = 6 + 16 * n;
  header[i] = header[i + 1] = size % 256;
  header.writeUInt16LE(1, i + 4);
  header.writeUInt16LE(32, i + 6);
  header.writeUInt32LE(frame.length, i + 8);
  header.writeUInt32LE(offset, i + 12);
  offset += frame.length;
  return frame;
});
save("loadowl.ico", Buffer.concat([header, ...frames]));
