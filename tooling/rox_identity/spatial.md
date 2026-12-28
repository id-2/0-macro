# Spatial identity

The web and Tauri component, SVG exporter and SwiftUI module share the same
100-unit coordinate system. The glyph always uses a 9.2-unit pen. Its
four strokes each have two cubic segments, so all 19 poses can interpolate
without moving the outer plate. Clear is the default, with Frost and Prism
as optional color treatments.

The web renderer follows the pointer inside the tile. In the native SwiftUI
view, local macOS hover moves the light by up to 36 horizontal and 34 vertical
units. Touch an interactive iOS tile to move its highlight by the same amount.
The surface catches 74% of that movement. The glyph uses solid ink.
On visionOS the surface and glyph sit at 74% and 30% of a depth budget of
5% of the tile width. The system handles hover. Rox never reads gaze data.

## Source and generation

- [spatial.ts](../../apps/web/src/lib/core/identity/spatial.ts) defines the
  radius, light origin, travel and relative layer depths.
- [finish.ts](../../apps/web/src/lib/core/identity/finish.ts) supplies colors.
  [geometry.ts](../../apps/web/src/lib/core/identity/geometry.ts) supplies the
  contours. [motion.ts](../../apps/web/src/lib/core/identity/motion.ts) owns the pen.
- Run `bun tooling/rox_identity/spatial.ts` at the repository root to rebuild
  the Swift constants and paths. Run it with `--check` to detect drift.
  Commit the generated file with any token or symbol changes.

## Native surfaces

The [Swift package](../../apps/web/tauri/ios_push_plugin/store/Package.swift)
exports `RoxSpatial`. Link that product and import `RoxSpatial` to use
`RoxSpatialMark(size: 64, material: .prism, interactive: true)`.
The active view runs R → O → X → R continuously, holding each letter for
620 ms and morphing for 580 ms. Pass a symbol to drive pose changes from
the host. The host supplies the accessible button name. Reduce Motion stops
the loop, hover and depth. Increased contrast, Reduce Transparency and sizes
under 32 points flatten the material and keep the contour clock independent.

The [iOS widget overlay](../../apps/web/docs/ios-releases.md) links this
product for full-color Home Screen and Live Activity artwork. A transfer
shows its direction. Working shows Play. Widget and Live Activity updates
use the system timeline and interpolate poses as allowed by the host.
Compact surfaces use the same outline in monochrome. The three-target release lane and signing settings are unchanged.

The shipping macOS application uses the web component and generated Dock
art. To inspect the reusable SwiftUI version, open the package in Xcode,
select a macOS 14+, iOS 17+ or visionOS simulator destination and open
`Sources/RoxSpatial/RoxSpatialMark.swift` in the live canvas. Tap any tile
to compare all three materials. The preview uses the Play sequence generated
from the web editor, including the squircle and the three arrow directions. The repository has no visionOS application target.
