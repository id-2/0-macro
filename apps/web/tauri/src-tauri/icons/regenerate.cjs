// Manual artwork build only. Native builds consume the checked-in files.
const { existsSync, mkdirSync, readFileSync, writeFileSync } = require('node:fs');
const { dirname, resolve } = require('node:path');
const sharp = require('sharp');

const master = readFileSync(resolve(__dirname, '../../../../../tooling/rox_identity/launcher.svg'), 'utf8');
const retinaSuffix = '@2x';
const apple = '../gen/apple/Assets.xcassets';
const android = '../gen/android/app/src/main/res';
const glyph = master.match(/<path [^>]+\/>/g);
if (glyph?.length !== 1) throw new Error('Expected a single stroked path in launcher.svg');
const path = glyph[0].match(/ d="([^"]+)"/)[1];
const weight = glyph[0].match(/stroke-width="([^"]+)"/)[1];
// The same vector is used at every scale. Render the exact cubic curves
// instead of reconstructing an approximate R from lines and circles.
async function draw(size, kind) {
  const square = kind === 'apple' || kind === 'mask';
  let svg = master;
  if (square) svg = svg.replaceAll(/rx="[^"]+"/g, 'rx="0"').replace(/fill-opacity="[^"]+"/, 'fill-opacity="1"');
  if (kind === 'round') svg = svg.replaceAll(/rx="[^"]+"/g, 'rx="50"');
  if (kind === 'mac') svg = svg.replace('0 0 100 100', '-12.5 -12.5 125 125');
  if (kind === 'foreground') {
    svg = `<svg xmlns="http://www.w3.org/2000/svg" width="1024" height="1024" viewBox="-25 -25 150 150">${glyph[0]}</svg>`;
  }
  if (kind === 'mask') svg = svg.replace('<path ', '<path transform="translate(5 5) scale(.9)" ');
  const image = sharp(Buffer.from(svg)).resize(size, size);
  const output = square ? image.removeAlpha() : image.ensureAlpha();
  return { pixels: await output.raw().toBuffer(), channels: square ? 3 : 4 };
}
const checking = process.argv.includes('--check');
let count = 0;

function previous(file) {
  const output = resolve(__dirname, file);
  return existsSync(output) ? readFileSync(output) : undefined;
}

function write(file, contents) {
  count++;
  const output = resolve(__dirname, file);
  if (previous(file)?.equals(Buffer.from(contents))) return;
  if (checking) throw new Error(`Stale or missing launcher asset: ${file}`);
  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, contents);
}

// Compare decoded pixels, dimensions and channel count. Keep equal PNG
// streams so a libpng upgrade cannot churn every icon and its containers.
async function encode(pixels, channels, size, existing) {
  const raw = Buffer.from(pixels);
  if (existing?.length >= 24 && existing.readUInt32BE(0) === 0x89504e47) {
    try {
      const decoded = await sharp(existing, { limitInputPixels: 1024 ** 2 })
        .raw().toBuffer({ resolveWithObject: true });
      const { width, height, channels: actual } = decoded.info;
      if (width === size && height === size && actual === channels && raw.equals(decoded.data)) {
        return existing;
      }
    } catch {
      // Corrupt frames must be regenerated or reported by --check.
    }
  }
  return sharp(raw, { raw: { width: size, height: size, channels } })
    .png({ compressionLevel: 9 }).toBuffer();
}

async function png(file, size, kind = 'app') {
  const { pixels, channels } = await draw(size, kind);
  const bytes = await encode(pixels, channels, size, previous(file));
  write(file, bytes);
  return bytes;
}

// Store PNG frames directly in the ICO. Every entry is rendered at its
// own pixel grid, including the two tiny frames with no standalone PNG.
async function windowsIcon() {
  const sizes = [16, 24, 32, 48, 64, 128, 256];
  const header = Buffer.alloc(6 + 16 * sizes.length);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(sizes.length, 4);
  const old = previous('icon.ico');
  const frames = [];
  let offset = header.length;
  for (const [index, size] of sizes.entries()) {
    const pos = 6 + 16 * index;
    let prior;
    if (old?.length >= header.length) {
      const start = old.readUInt32LE(pos + 12);
      prior = old.subarray(start, start + old.readUInt32LE(pos + 8));
    }
    const { pixels, channels } = await draw(size, 'app');
    const bytes = await encode(pixels, channels, size, prior);
    header[pos] = header[pos + 1] = size % 256;
    header.writeUInt16LE(1, pos + 4);
    header.writeUInt16LE(32, pos + 6);
    header.writeUInt32LE(bytes.length, pos + 8);
    header.writeUInt32LE(offset, pos + 12);
    offset += bytes.length;
    frames.push(bytes);
  }
  write('icon.ico', Buffer.concat([header, ...frames]));
}

async function desktop() {
  const tile = await png('app-icon.png', 1024);
  write('../../icon.png', tile);
  for (const size of [32, 64, 128]) {
    await png(`${size}x${size}.png`, size);
  }
  await png(`128x128${retinaSuffix}.png`, 256);
  await png('icon.png', 512);
  await png('StoreLogo.png', 50);
  for (const size of [30, 44, 71, 89, 107, 142, 150, 284, 310]) {
    await png(`Square${size}x${size}Logo.png`, size);
  }
  await windowsIcon();
}

// PNG-based ICNS chunks keep the Retina scale metadata even when two
// representations have the same physical dimensions. No Xcode needed.
function chunk(tag, bytes) {
  const header = Buffer.alloc(8);
  header.write(tag);
  header.writeUInt32BE(8 + bytes.length, 4);
  return Buffer.concat([header, bytes]);
}

async function macOS() {
  const chunks = [];
  for (const [points, normal, retina] of [
    [16, 'icp4', 'ic11'],
    [32, 'icp5', 'ic12'],
    [128, 'ic07', 'ic13'],
    [256, 'ic08', 'ic14'],
    [512, 'ic09', 'ic10'],
  ]) {
    for (const scale of [1, 2]) {
      const pixels = points * scale;
      const suffix = scale === 2 ? retinaSuffix : '';
      const bytes = await png(`icon.iconset/icon_${points}x${points}${suffix}.png`, pixels, 'mac');
      chunks.push(chunk(scale === 2 ? retina : normal, bytes));
    }
  }
  const icns = chunk('icns', Buffer.concat(chunks));
  write('icon.icns', icns);
  write('macos/Rox.icns', icns);
}

async function appleAssets() {
  const folder = `${apple}/AppIcon.appiconset`;
  const files = JSON.parse(readFileSync(resolve(__dirname, folder, 'Contents.json'), 'utf8'));
  for (const { filename, size, scale } of files.images) {
    const pixels = Number.parseFloat(size) * Number.parseInt(scale, 10);
    await png(`${folder}/${filename}`, pixels, 'apple');
  }
  await png('macos/Rox.icon/Assets/mobile.png', 1024, 'apple');

  // CallKit tints the alpha channel of a 40-point template. Use the same
  // inset as the Android notification mask and leave the tile transparent.
  const call = `<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="12.5 12.5 75 75">
    ${glyph[0].replace(/stroke="[^"]+"/, 'stroke="#fff"')}
  </svg>`;
  for (const [name, points] of [['LaunchMark', 96], ['CallMark', 40]]) {
    const images = [];
    const folder = `${apple}/${name}.imageset`;
    for (const scale of [1, 2, 3]) {
      const filename = `${name}-${scale}x.png`;
      images.push({ idiom: 'universal', filename, scale: `${scale}x` });
      const output = `${folder}/${filename}`;
      const size = scale * points;
      if (name === 'CallMark') {
        const mask = await sharp(Buffer.from(call)).resize(size, size).ensureAlpha().raw().toBuffer();
        const bytes = await encode(mask, 4, size, previous(output));
        write(output, bytes);
      } else {
        await png(output, size);
      }
    }
    const contents = { images, info: { version: 1, author: 'xcode' } };
    write(`${folder}/Contents.json`, JSON.stringify(contents, null, 2) + '\n');
  }
}

// Export only the master stroke for system tinting. The plate and its
// highlight would otherwise become part of the silhouette on themed launchers.
function androidMask(dp, viewport) {
  const offset = (viewport - 100) / 2;
  return `<vector xmlns:android="http://schemas.android.com/apk/res/android"
    android:width="${dp}dp" android:height="${dp}dp"
    android:viewportWidth="${viewport}" android:viewportHeight="${viewport}">
    <group android:translateX="${offset}" android:translateY="${offset}">
        <path android:fillColor="@android:color/transparent"
            android:strokeColor="#FFFFFFFF" android:strokeWidth="${weight}"
            android:strokeLineJoin="round" android:strokeLineCap="round"
            android:pathData="${path}" />
    </group>
</vector>
`;
}

async function androidAssets() {
  // A 72dp composition inside the 108dp adaptive layer gives the 56% mark
  // a 40.32dp box, fully inside the central 66dp safe circle.
  write(`${android}/drawable/ic_launcher_monochrome.xml`, androidMask(108, 150));

  // Keep the stops aligned with the 72dp tile in the adaptive layer.
  const ice = master.match(/<linearGradient id="rox-plate"[^>]*>(.*?)<\/linearGradient>/s);
  const colors = ice?.[1].match(/<stop [^>]+\/>/g);
  if (!colors || colors.length < 2) throw new Error('Missing ice gradient in launcher.svg');
  const stops = colors.map((stop) => {
    const color = stop.match(/stop-color="(#[0-9A-Fa-f]{6})"/)[1];
    const offset = Number(stop.match(/offset="([^"]+)"/)?.[1] ?? 0);
    return `                <item android:offset="${offset}" android:color="${color}" />`;
  });
  write(`${android}/drawable/ic_launcher_background.xml`, `<?xml version="1.0" encoding="utf-8"?>
<vector xmlns:android="http://schemas.android.com/apk/res/android"
    xmlns:aapt="http://schemas.android.com/aapt"
    android:width="108dp" android:height="108dp"
    android:viewportWidth="150" android:viewportHeight="150">
    <path android:pathData="M0 0H150V150H0Z">
        <aapt:attr name="android:fillColor">
            <gradient android:type="linear" android:startX="0" android:startY="25"
                android:endX="0" android:endY="125">
${stops.join('\n')}
            </gradient>
        </aapt:attr>
    </path>
</vector>
`);

  write(`${android}/values/ic_launcher_background.xml`, `<?xml version="1.0" encoding="utf-8"?>
<resources>
  <color name="ic_launcher_background">${colors[1].match(/stop-color="([^"]+)"/)[1]}</color>
</resources>
`);
  for (const [density, ratio] of [
    ['mdpi', 1], ['hdpi', 1.5], ['xhdpi', 2], ['xxhdpi', 3], ['xxxhdpi', 4],
  ]) {
    const folder = `${android}/mipmap-${density}`;
    await png(`${folder}/ic_launcher.png`, 48 * ratio);
    await png(`${folder}/ic_launcher_round.png`, 48 * ratio, 'round');
    await png(`${folder}/ic_launcher_foreground.png`, 108 * ratio, 'foreground');
    await png(`${android}/drawable-${density}/rox_launch_mark.png`, 96 * ratio);
  }

  // Notification icons are system-tinted alpha masks. Increase the mark
  // to 75% of the 24dp canvas to keep the counter open at small sizes.
  const notification = androidMask(24, 75);
  // Each plugin owns its Android resources and compiles independently.
  write('../../android_push_plugin/android/src/main/res/drawable/ic_rox_notification.xml', notification);
  write('../../callkit_plugin/android/src/main/res/drawable/rox_call_notification.xml', notification);
}

// Keep URLs used by old installs, emails and desktop notifications valid.
async function webAssets() {
  const web = '../../../public/';
  const site = '../../../../marketing/public/';
  const full = readFileSync(resolve(__dirname, 'app-icon.png'));
  const ico = readFileSync(resolve(__dirname, 'icon.ico'));
  for (const directory of ['', 'local/', 'dev/']) {
    write(web + directory + 'rox-mark.png', full);
    await png(web + directory + 'icon.png', 32);
    if (directory === 'local/') continue;
    write(web + directory + 'favicon.ico', ico);
    for (const size of [192, 512])
      await png(web + directory + 'logo' + size + '.png', size);
  }
  write('../../../src/lib/core/assets/favicon.ico', ico);
  await png(web + 'apple-touch-icon.png', 180, 'apple');
  await png(web + 'maskable.png', 512, 'mask');
  write(site + 'rox-mark.png', full);
  write(site + 'logo.png', full);
  await png(site + 'logo-rox-256.png', 256);
  await png(site + 'apple-touch-icon.png', 180, 'apple');
}

async function generate() {
  await desktop();
  await webAssets();
  await macOS();
  await appleAssets();
  await androidAssets();
  console.log(`${checking ? 'Checked' : 'Generated'} ${count} assets`);
}

generate().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
