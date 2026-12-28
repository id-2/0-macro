// Manual artwork build only. Native builds consume the checked-in files.
const { execFileSync } = require('node:child_process');
const { mkdirSync, readFileSync, writeFileSync } = require('node:fs');
const { dirname, resolve } = require('node:path');
const sharp = require('sharp');

const master = readFileSync(resolve(__dirname, '../../../public/rox-mark.svg'), 'utf8');
const retinaSuffix = '@2x';
const apple = '../gen/apple/Assets.xcassets';
const android = '../gen/android/app/src/main/res';
const glyph = master.match(/<path [^>]+\/>/g);
if (glyph?.length !== 1) throw new Error('Expected a single stroked path in rox-mark.svg');
const path = glyph[0].match(/ d="([^"]+)"/)[1];
const weight = glyph[0].match(/stroke-width="([^"]+)"/)[1];
// System masks supply their own edges. Fill the whole background before
// applying optical layers so there is no alpha channel or dark matte.
const fullBleed = ['ice', 'rox-pool', 'rox-shine'].map((layer) =>
  `<rect width="100" height="100" fill="url(#${layer})"/>`
).join('');
const square = master.replace(/<rect [^>]+\/>/g, '').replace('</defs>', '</defs>' + fullBleed);

function write(file, contents) {
  const output = resolve(__dirname, file);
  mkdirSync(dirname(output), { recursive: true });
  writeFileSync(output, contents);
}

// Retain RGBA for Tauri and opaque RGB for App Store artwork.
async function render(svg, size, opaque = false) {
  const image = sharp(Buffer.from(svg)).resize(size, size);
  if (opaque) image.flatten({ background: '#E7FAFF' });
  else image.ensureAlpha();
  return image.png({ compressionLevel: 9 }).toBuffer();
}

async function desktop() {
  const tile = await render(master, 1024);
  write('../../icon.png', tile);
  write('app-icon.png', tile);
  for (const size of [32, 64, 128]) {
    write(`${size}x${size}.png`, await render(master, size));
  }
  write(`128x128${retinaSuffix}.png`, await render(master, 256));
  write('icon.png', await render(master, 512));
  write('StoreLogo.png', await render(master, 50));
  for (const size of [30, 44, 71, 89, 107, 142, 150, 284, 310]) {
    write(`Square${size}x${size}Logo.png`, await render(master, size));
  }
  execFileSync('magick', ['app-icon.png', '-define', 'icon:auto-resize=256,128,64,48,32,24,16', 'icon.ico'], {
    cwd: __dirname,
  });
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
      const inset = Math.round(pixels * 0.1);
      const art = await render(master, pixels - 2 * inset);
      const bytes = await sharp(art).extend({
        top: inset, bottom: inset, left: inset, right: inset,
        background: '#00000000',
      }).png({ compressionLevel: 9 }).toBuffer();
      const suffix = scale === 2 ? retinaSuffix : '';
      write(`icon.iconset/icon_${points}x${points}${suffix}.png`, bytes);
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
    write(`${folder}/${filename}`, await render(square, pixels, true));
  }
  write('macos/Rox.icon/Assets/mobile.png', await render(square, 1024, true));

  // CallKit tints the alpha channel of a 40-point template. Use the same
  // inset as the Android notification mask and leave the tile transparent.
  const call = `<svg xmlns="http://www.w3.org/2000/svg" width="120" height="120" viewBox="12.5 12.5 75 75">
    ${glyph[0].replace(/stroke="[^"]+"/, 'stroke="#fff"')}
  </svg>`;
  for (const [name, art, points] of [['LaunchMark', master, 96], ['CallMark', call, 40]]) {
    const images = [];
    const folder = `${apple}/${name}.imageset`;
    for (const scale of [1, 2, 3]) {
      const filename = `${name}-${scale}x.png`;
      images.push({ idiom: 'universal', filename, scale: `${scale}x` });
      write(`${folder}/${filename}`, await render(art, scale * points));
    }
    const contents = { images, info: { version: 1, author: 'xcode' } };
    write(`${folder}/Contents.json`, JSON.stringify(contents, null, 2) + '\n');
  }
}

// Export only the master stroke for system tinting. The bevel and cast
// shadow would otherwise become part of the silhouette on themed launchers.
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
  // A 72dp composition inside the 108dp adaptive layer gives the 60% mark
  // a 43.2dp box, fully inside the central 66dp safe circle.
  const foreground = master.replace(/<rect [^>]+\/>/g, '')
    .replace('viewBox="0 0 100 100"', 'viewBox="-25 -25 150 150"');
  write(`${android}/drawable/ic_launcher_monochrome.xml`, androidMask(108, 150));

  // Keep all four stops aligned with the 72dp tile in the adaptive layer.
  const ice = master.match(/<linearGradient id="ice"[^>]*>(.*?)<\/linearGradient>/s);
  const colors = ice?.[1].match(/<stop [^>]+\/>/g);
  if (!colors || colors.length < 2) throw new Error('Missing ice gradient in rox-mark.svg');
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

  const round = master.replace(/rx="[^"]+"/g, 'rx="50"');
  for (const [density, ratio] of [
    ['mdpi', 1], ['hdpi', 1.5], ['xhdpi', 2], ['xxhdpi', 3], ['xxxhdpi', 4],
  ]) {
    const folder = `${android}/mipmap-${density}`;
    write(`${folder}/ic_launcher.png`, await render(master, 48 * ratio));
    write(`${folder}/ic_launcher_round.png`, await render(round, 48 * ratio));
    write(`${folder}/ic_launcher_foreground.png`, await render(foreground, 108 * ratio));
    write(`${android}/drawable-${density}/rox_launch_mark.png`, await render(master, 96 * ratio));
  }

  // Notification icons are system-tinted alpha masks. Increase the mark
  // to 80% of the 24dp canvas to keep the counter open at small sizes.
  const notification = androidMask(24, 75);
  // Each plugin owns its Android resources and compiles independently.
  write('../../android_push_plugin/android/src/main/res/drawable/ic_rox_notification.xml', notification);
  write('../../callkit_plugin/android/src/main/res/drawable/rox_call_notification.xml', notification);
}

// Keep URLs used by old installs, emails and desktop notifications valid.
async function webAssets() {
  const web = '../../../public/';
  const site = '../../../../marketing/public/';
  const full = await render(master, 1024);
  const ico = readFileSync(resolve(__dirname, 'icon.ico'));
  for (const directory of ['', 'local/', 'dev/']) {
    write(web + directory + 'rox-mark.png', full);
    write(web + directory + 'icon.png', await render(master, 32));
    if (directory === 'local/') continue;
    write(web + directory + 'favicon.ico', ico);
    for (const size of [192, 512])
      write(web + directory + 'logo' + size + '.png', await render(master, size));
  }
  write('../../../src/lib/core/assets/favicon.ico', ico);
  write(web + 'apple-touch-icon.png', await render(square, 180, true));
  write(web + 'maskable.png', await render(square.replace('<path ', '<path transform="translate(5 5) scale(.9)" '), 512, true));
  write(site + 'rox-mark.png', full);
  write(site + 'logo.png', full);
  write(site + 'logo-rox-256.png', await render(master, 256));
  write(site + 'apple-touch-icon.png', await render(square, 180, true));
  write('../../../../docs/favicon.svg', master);
}

async function generate() {
  await desktop();
  await webAssets();
  await macOS();
  await appleAssets();
  await androidAssets();
}

generate().catch((error) => {
  console.error(error);
  process.exitCode = 1;
});
