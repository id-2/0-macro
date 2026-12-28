#if canImport(SwiftUI)
import RoxActivityModel
import SwiftUI

@available(iOS 17, macOS 14, visionOS 1, *)
struct Glass {
    let sky, base, ink, shade, rim, specular: Color
    let opacity: Double
}

@available(iOS 17, macOS 14, visionOS 1, *)
extension RoxMaterial {
    public var glassInk: Color { glass.shade }

    public var glassBackground: LinearGradient {
        LinearGradient(colors: [.white, glass.sky, glass.base.opacity(0.45), glass.sky],
                       startPoint: .topLeading, endPoint: .bottomTrailing)
    }
}

// The generator enforces four strokes with two cubics each. SwiftUI can
// retarget a morph from the current interpolated points on a second tap.
@available(iOS 17, macOS 14, visionOS 1, *)
private struct Contour: VectorArithmetic {
    var points: [CGFloat]

    static let zero = Contour(points: Array(repeating: 0, count: 56))

    static func + (lhs: Self, rhs: Self) -> Self {
        Contour(points: zip(lhs.points, rhs.points).map { $0.0 + $0.1 })
    }

    static func - (lhs: Self, rhs: Self) -> Self {
        Contour(points: zip(lhs.points, rhs.points).map { $0.0 - $0.1 })
    }

    mutating func scale(by rhs: Double) {
        for i in points.indices { points[i] *= CGFloat(rhs) }
    }

    var magnitudeSquared: Double { Double(points.reduce(0) { $0 + $1 * $1 }) }
}

@available(iOS 17, macOS 14, visionOS 1, *)
private struct SymbolShape: Shape {
    var animatableData: Contour

    func path(in rect: CGRect) -> Path {
        let points = animatableData.points
        func point(_ i: Int) -> CGPoint {
            CGPoint(x: rect.minX + rect.width * points[i] / 100,
                    y: rect.minY + rect.height * points[i + 1] / 100)
        }
        var path = Path()
        for i in stride(from: 0, to: points.count, by: 14) {
            path.move(to: point(i))
            path.addCurve(to: point(i + 6), control1: point(i + 2), control2: point(i + 4))
            path.addCurve(to: point(i + 12), control1: point(i + 8), control2: point(i + 10))
        }
        return path
    }
}

/// A shared outline for the full-color tile and monochrome system surfaces.
/// With no supplied pose the foreground view follows the three-letter loop.
/// WidgetKit and ActivityKit provide poses on their own update schedule.
@available(iOS 17, macOS 14, visionOS 1, *)
public struct RoxSpatialGlyph: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.scenePhase) private var scenePhase
    private let size: CGFloat
    private let symbol: RoxSymbol?

    public init(size: CGFloat, symbol: RoxSymbol? = nil) {
        self.size = size
        self.symbol = symbol
    }

    private func outline(_ pose: RoxSymbol) -> some View {
        SymbolShape(animatableData: Contour(points: pose.points))
            .stroke(style: StrokeStyle(lineWidth: size * RoxOptics.pen / 100,
                                       lineCap: .round, lineJoin: .round))
            .frame(width: size, height: size)
    }

    public var body: some View {
        if let symbol {
            outline(symbol)
                .animation(reduceMotion ? nil : .easeInOut(duration: RoxOptics.move), value: symbol)
        } else if reduceMotion || scenePhase != .active {
            outline(.r)
        } else {
            PhaseAnimator([RoxSymbol.r, .o, .x]) { pose in
                outline(pose)
            } animation: { _ in
                .easeInOut(duration: RoxOptics.move).delay(RoxOptics.hold)
            }
        }
    }
}

/// A single continuous plate with solid ink. Hover and depth affect only the
/// plate and can be disabled independently of the automatic contour loop.
@available(iOS 17, macOS 14, visionOS 1, *)
public struct RoxSpatialMark: View {
    @Environment(\.accessibilityReduceMotion) private var reduceMotion
    @Environment(\.accessibilityReduceTransparency) private var opaque
    @Environment(\.colorSchemeContrast) private var contrast
    @State private var pointer = CGPoint.zero
    private let size: CGFloat
    private let material: RoxMaterial
    private let symbol: RoxSymbol?
    private let interactive: Bool

    public init(size: CGFloat, material: RoxMaterial = .clear, symbol: RoxSymbol? = nil,
                interactive: Bool = false) {
        self.size = size
        self.material = material
        self.symbol = symbol
        self.interactive = interactive
    }

    private var flat: Bool { opaque || contrast == .increased || size < 32 }
    private var moves: Bool { interactive && !reduceMotion && !flat }

    private func point(_ x: CGFloat, _ y: CGFloat, depth: CGFloat) -> UnitPoint {
        let amount = moves ? depth : 0
        return UnitPoint(x: (x + pointer.x * RoxOptics.travelX * amount) / 100,
                         y: (y + pointer.y * RoxOptics.travelY * amount) / 100)
    }

    private var tile: some View {
        let glass = material.glass
        let scale = size / 100
        let border = RoundedRectangle(cornerRadius: scale * RoxOptics.radius, style: .continuous)
        let ink = flat ? glass.shade : glass.ink
        return ZStack {
            border.fill(material.glassBackground)
                .background(.white.opacity(flat ? 1 : glass.opacity), in: border)
            if !flat {
                border.fill(RadialGradient(
                    colors: [.white.opacity(0.92), .white.opacity(0)],
                    center: point(RoxOptics.lightX, RoxOptics.lightY, depth: 1),
                    startRadius: 0, endRadius: scale * 57
                ))
                border.fill(LinearGradient(
                    stops: [
                        .init(color: .white.opacity(0), location: 0.28),
                        .init(color: .white.opacity(0.55), location: 0.4),
                        .init(color: .white.opacity(0), location: 0.60),
                        .init(color: glass.specular.opacity(0.05), location: 0.93),
                    ],
                    startPoint: point(23, 4, depth: RoxOptics.sheenDepth),
                    endPoint: point(72, 83, depth: RoxOptics.sheenDepth)
                ))
                #if os(visionOS)
                .offset(z: moves ? scale * 5 * RoxOptics.sheenDepth : 0)
                #endif
            }
            RoxSpatialGlyph(size: size, symbol: symbol)
                .foregroundStyle(ink)
                #if os(visionOS)
                .offset(z: moves ? scale * 5 * RoxOptics.glyphDepth : 0)
                #endif
        }
        .frame(width: size, height: size)
    }

    private func illuminate(_ location: CGPoint) {
        func axis(_ p: CGFloat) -> CGFloat { min(1, max(-1, 2 * p / size - 1)) }
        pointer = CGPoint(x: axis(location.x), y: axis(location.y))
    }

    public var body: some View {
        if moves {
            #if os(macOS)
            tile.onContinuousHover { phase in
                switch phase {
                case .active(let p): illuminate(p)
                case .ended: pointer = .zero
                }
            }
            #elseif os(iOS)
            // Listen on the interactive tile only. A parent button retains
            // its own tap gesture.
            tile.hoverEffect(.highlight)
                .simultaneousGesture(
                    DragGesture(minimumDistance: 0, coordinateSpace: .local)
                        .onChanged { illuminate($0.location) }
                        .onEnded { _ in pointer = .zero }
                )
                .onDisappear { pointer = .zero }
            #elseif os(visionOS)
            tile.hoverEffect(.highlight)
            #else
            tile
            #endif
        } else {
            tile
        }
    }
}

#if DEBUG
@available(iOS 17, macOS 14, visionOS 1, *)
private struct GlassPreview: View {
    private let sequence = RoxSymbol.playSequence
    @State private var index: Int?

    var body: some View {
        HStack(spacing: 22) {
            ForEach([RoxMaterial.clear, .frost, .prism], id: \.self) { finish in
                Button {
                    let next = (index ?? -1) + 1
                    index = next < sequence.count ? next : nil
                } label: {
                    RoxSpatialMark(size: 108, material: finish,
                                   symbol: index.map { sequence[$0] }, interactive: true)
                }
                .buttonStyle(.plain)
                .accessibilityLabel("Rox")
            }
        }
        .padding(30)
    }
}

@available(iOS 17, macOS 14, visionOS 1, *)
private struct RoxSpatialMarkPreviews: PreviewProvider {
    static var previews: some View { GlassPreview() }
}
#endif
#endif
