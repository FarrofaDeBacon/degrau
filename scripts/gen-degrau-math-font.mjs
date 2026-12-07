#!/usr/bin/env node
// Generates a minimal, spec-compliant TrueType font (SFNT) containing
// .notdef (gid 0) and U+221A SQUARE ROOT '√' (gid 1) with clean geometric
// sans-serif stroke contours (UPEM = 1000, ascender = 880, descender = -200).
import fs from "node:fs";
import path from "node:path";
import { fileURLToPath } from "node:url";

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

function u16(v) {
  const b = Buffer.alloc(2);
  b.writeUInt16BE(v & 0xffff, 0);
  return b;
}
function i16(v) {
  const b = Buffer.alloc(2);
  b.writeInt16BE(v, 0);
  return b;
}
function u32(v) {
  const b = Buffer.alloc(4);
  b.writeUInt32BE(v >>> 0, 0);
  return b;
}
function tag(s) {
  return Buffer.from(s, "ascii");
}
function pad4(buf) {
  const rem = buf.length % 4;
  return rem === 0 ? buf : Buffer.concat([buf, Buffer.alloc(4 - rem)]);
}
function checksum(buf) {
  const padded = pad4(buf);
  let sum = 0;
  for (let i = 0; i < padded.length; i += 4) {
    sum = (sum + padded.readUInt32BE(i)) >>> 0;
  }
  return sum;
}

// Build a simple TrueType glyph from a list of clockwise contours (array of [x, y] on-curve points).
function buildSimpleGlyph(contours) {
  let xMin = 32767,
    yMin = 32767,
    xMax = -32768,
    yMax = -32768;
  const endPts = [];
  const allPts = [];
  for (const contour of contours) {
    for (const [x, y] of contour) {
      if (x < xMin) xMin = x;
      if (y < yMin) yMin = y;
      if (x > xMax) xMax = x;
      if (y > yMax) yMax = y;
      allPts.push([x, y]);
    }
    endPts.push(allPts.length - 1);
  }

  const header = Buffer.concat([
    i16(contours.length),
    i16(xMin),
    i16(yMin),
    i16(xMax),
    i16(yMax),
    ...endPts.map((e) => u16(e)),
    u16(0), // instructionLength = 0
  ]);

  // All points on-curve, stored as 2-byte signed deltas (flag = 0x01)
  const flags = Buffer.alloc(allPts.length, 0x01);
  const xBuf = Buffer.alloc(allPts.length * 2);
  const yBuf = Buffer.alloc(allPts.length * 2);
  let prevX = 0;
  let prevY = 0;
  for (let i = 0; i < allPts.length; i++) {
    const dx = allPts[i][0] - prevX;
    const dy = allPts[i][1] - prevY;
    xBuf.writeInt16BE(dx, i * 2);
    yBuf.writeInt16BE(dy, i * 2);
    prevX = allPts[i][0];
    prevY = allPts[i][1];
  }

  return {
    buf: pad4(Buffer.concat([header, flags, xBuf, yBuf])),
    bbox: { xMin, yMin, xMax, yMax },
  };
}

// Glyph 0: .notdef (empty rectangle outline)
const notdef = buildSimpleGlyph([
  [
    [80, 0],
    [80, 700],
    [520, 700],
    [520, 0],
  ],
  [
    [140, 60],
    [460, 60],
    [460, 640],
    [140, 640],
  ],
]);

// Glyph 1: U+221A SQUARE ROOT '√' — crisp geometric sans-serif radical sign
// Clockwise outer contour, balanced with Segoe UI / system sans-serif metrics (UPEM 1000)
const radical = buildSimpleGlyph([
  [
    [42, 342],
    [172, 412],
    [322, 108],
    [564, 836],
    [648, 836],
    [358, -36],
    [286, -36],
    [136, 314],
    [68, 280],
  ],
]);

const glyf = Buffer.concat([notdef.buf, radical.buf]);
// loca format 0 (short offsets divided by 2)
const loca = Buffer.concat([
  u16(0),
  u16(notdef.buf.length / 2),
  u16(glyf.length / 2),
]);

const xMinAll = Math.min(notdef.bbox.xMin, radical.bbox.xMin);
const yMinAll = Math.min(notdef.bbox.yMin, radical.bbox.yMin);
const xMaxAll = Math.max(notdef.bbox.xMax, radical.bbox.xMax);
const yMaxAll = Math.max(notdef.bbox.yMax, radical.bbox.yMax);

const head = Buffer.concat([
  u32(0x00010000), // version 1.0
  u32(0x00010000), // fontRevision 1.0
  u32(0), // checkSumAdjustment (patched at end)
  u32(0x5f0f3cf5), // magicNumber
  u16(0x000b), // flags
  u16(1000), // unitsPerEm
  Buffer.alloc(8), // created
  Buffer.alloc(8), // modified
  i16(xMinAll),
  i16(yMinAll),
  i16(xMaxAll),
  i16(yMaxAll),
  u16(0), // macStyle
  u16(8), // lowestRecPPEM
  i16(2), // fontDirectionHint
  i16(0), // indexToLocFormat = 0 (short)
  i16(0), // glyphDataFormat
]);

const hhea = Buffer.concat([
  u32(0x00010000), // version
  i16(880), // ascender
  i16(-200), // descender
  i16(0), // lineGap
  u16(660), // advanceWidthMax
  i16(42), // minLeftSideBearing
  i16(12), // minRightSideBearing
  i16(xMaxAll), // xMaxExtent
  i16(1), // caretSlopeRise
  i16(0), // caretSlopeRun
  i16(0), // caretOffset
  i16(0),
  i16(0),
  i16(0),
  i16(0),
  i16(0), // metricDataFormat
  u16(2), // numberOfHMetrics
]);

const hmtx = Buffer.concat([
  u16(600),
  i16(80), // gid 0 (.notdef)
  u16(660),
  i16(42), // gid 1 (U+221A)
]);

const maxp = Buffer.concat([
  u32(0x00010000), // version 1.0
  u16(2), // numGlyphs
  u16(9), // maxPoints
  u16(2), // maxContours
  u16(0),
  u16(0),
  u16(2), // maxZones
  u16(0),
  u16(0),
  u16(0),
  u16(0),
  u16(0),
  u16(0),
  u16(0),
  u16(0),
]);

// cmap format 4 mapping U+221A -> gid 1
const segCount = 2; // segment 1: 0x221A..0x221A, segment 2: 0xFFFF..0xFFFF
const idDelta1 = (1 - 0x221a) & 0xffff;
const subtable = Buffer.concat([
  u16(4), // format
  u16(16 + segCount * 8), // length = 32
  u16(0), // language
  u16(segCount * 2), // segCountX2 = 4
  u16(4), // searchRange
  u16(1), // entrySelector
  u16(0), // rangeShift
  u16(0x221a),
  u16(0xffff), // endCode
  u16(0), // reservedPad
  u16(0x221a),
  u16(0xffff), // startCode
  u16(idDelta1),
  u16(1), // idDelta
  u16(0),
  u16(0), // idRangeOffset
]);

const cmap = Buffer.concat([
  u16(0), // version
  u16(2), // numTables (Windows Unicode BMP + Unicode BMP)
  // Record 1: platform 0 (Unicode), encoding 3 (BMP)
  u16(0),
  u16(3),
  u32(4 + 2 * 8),
  // Record 2: platform 3 (Windows), encoding 1 (Unicode BMP)
  u16(3),
  u16(1),
  u32(4 + 2 * 8),
  subtable,
]);

// OS/2 version 4 (96 bytes)
const os2 = Buffer.alloc(96);
os2.writeUInt16BE(4, 0); // version
os2.writeInt16BE(630, 2); // xAvgCharWidth
os2.writeUInt16BE(400, 4); // usWeightClass
os2.writeUInt16BE(5, 6); // usWidthClass
os2.writeUInt16BE(0, 8); // fsType = installable
os2.writeInt16BE(650, 10); // ySubscriptXSize
os2.writeInt16BE(600, 12); // ySubscriptYSize
os2.writeInt16BE(0, 14);
os2.writeInt16BE(75, 16);
os2.writeInt16BE(650, 18); // ySuperscriptXSize
os2.writeInt16BE(600, 20); // ySuperscriptYSize
os2.writeInt16BE(0, 22);
os2.writeInt16BE(350, 24);
os2.writeInt16BE(50, 26); // yStrikeoutSize
os2.writeInt16BE(300, 28); // yStrikeoutPosition
os2.writeUInt32BE(1 << 6, 46); // ulUnicodeRange2 bit 38 (Mathematical Operators: bit 6 of range2)
os2.write("DGRU", 58, "ascii"); // achVendID
os2.writeUInt16BE(0x00c0, 62); // fsSelection: REGULAR | USE_TYPO_METRICS
os2.writeUInt16BE(0x221a, 64); // usFirstCharIndex
os2.writeUInt16BE(0x221a, 66); // usLastCharIndex
os2.writeInt16BE(880, 68); // sTypoAscender
os2.writeInt16BE(-200, 70); // sTypoDescender
os2.writeInt16BE(0, 72); // sTypoLineGap
os2.writeUInt16BE(880, 74); // usWinAscent
os2.writeUInt16BE(200, 76); // usWinDescent
os2.writeUInt32BE(1, 78); // ulCodePageRange1
os2.writeUInt32BE(0, 82);
os2.writeInt16BE(520, 86); // sxHeight
os2.writeInt16BE(720, 88); // sCapHeight
os2.writeUInt16BE(0, 90); // usDefaultChar
os2.writeUInt16BE(0x0020, 92); // usBreakChar
os2.writeUInt16BE(1, 94); // usMaxContext

// name table (Windows Unicode UTF-16BE)
const nameEntries = [
  [1, "DegrauMath"],
  [2, "Regular"],
  [3, "DegrauMath-Regular-1.0"],
  [4, "DegrauMath"],
  [5, "Version 1.0"],
  [6, "DegrauMath-Regular"],
];
const nameRecords = [];
const stringChunks = [];
let strOffset = 0;
for (const [nameId, text] of nameEntries) {
  const utf16 = Buffer.alloc(text.length * 2);
  for (let i = 0; i < text.length; i++) {
    utf16.writeUInt16BE(text.charCodeAt(i), i * 2);
  }
  nameRecords.push(
    Buffer.concat([
      u16(3), // platformID: Windows
      u16(1), // encodingID: Unicode BMP
      u16(0x0409), // languageID: en-US
      u16(nameId),
      u16(utf16.length),
      u16(strOffset),
    ]),
  );
  stringChunks.push(utf16);
  strOffset += utf16.length;
}
const nameTable = Buffer.concat([
  u16(0), // format
  u16(nameRecords.length),
  u16(6 + nameRecords.length * 12), // stringOffset
  ...nameRecords,
  ...stringChunks,
]);

// post format 3.0 (no glyph names)
const post = Buffer.alloc(32);
post.writeUInt32BE(0x00030000, 0);
post.writeInt16BE(-100, 8); // underlinePosition
post.writeInt16BE(50, 10); // underlineThickness

const tables = [
  ["OS/2", os2],
  ["cmap", cmap],
  ["glyf", glyf],
  ["head", head],
  ["hhea", hhea],
  ["hmtx", hmtx],
  ["loca", loca],
  ["maxp", maxp],
  ["name", nameTable],
  ["post", post],
].sort((a, b) => (a[0] < b[0] ? -1 : 1));

const numTables = tables.length;
const searchRange = 1 << (Math.floor(Math.log2(numTables)) + 4);
const entrySelector = Math.floor(Math.log2(numTables));
const rangeShift = numTables * 16 - searchRange;

const offsetTable = Buffer.concat([
  u32(0x00010000), // sfntVersion (TrueType)
  u16(numTables),
  u16(searchRange),
  u16(entrySelector),
  u16(rangeShift),
]);

let currentOffset = 12 + numTables * 16;
const directoryEntries = [];
const paddedTables = [];
let headOffset = 0;

for (const [tName, rawBuf] of tables) {
  const padded = pad4(rawBuf);
  if (tName === "head") headOffset = currentOffset;
  directoryEntries.push(
    Buffer.concat([
      tag(tName),
      u32(checksum(rawBuf)),
      u32(currentOffset),
      u32(rawBuf.length),
    ]),
  );
  paddedTables.push(padded);
  currentOffset += padded.length;
}

const fontBuf = Buffer.concat([
  offsetTable,
  ...directoryEntries,
  ...paddedTables,
]);
const totalChecksum = checksum(fontBuf);
const checkSumAdjustment = (0xb1b0afba - totalChecksum) >>> 0;
fontBuf.writeUInt32BE(checkSumAdjustment, headOffset + 8);

const outPath = path.resolve(__dirname, "../static/fonts/degrau-math.ttf");
fs.mkdirSync(path.dirname(outPath), { recursive: true });
fs.writeFileSync(outPath, fontBuf);
console.log(`Generated ${outPath} (${fontBuf.length} bytes)`);
