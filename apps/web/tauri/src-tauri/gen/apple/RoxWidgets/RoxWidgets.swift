import ActivityKit
import RoxActivityModel
import RoxSpatial
import SwiftUI
import WidgetKit

@main
struct RoxWidgets: WidgetBundle {
    var body: some Widget {
        RoxStatusWidget()
        RoxLiveActivity()
    }
}

private enum Ice {
    static let paper = Color(red: 234 / 255, green: 245 / 255, blue: 254 / 255)
    static let rim = Color(red: 190 / 255, green: 219 / 255, blue: 240 / 255)
    static let attention = Color(red: 163 / 255, green: 57 / 255, blue: 87 / 255)
}

private extension RoxPhase {
    var title: LocalizedStringKey {
        switch self {
        case .idle: return "Idle"
        case .working: return "Working"
        case .waiting: return "Needs attention"
        case .decision: return "Decision needed"
        case .uploading: return "Uploading"
        case .downloading: return "Downloading"
        case .success: return "Complete"
        case .failure: return "Failed"
        }
    }

    // ActivityKit owns update timing. Use the same resting poses as the
    // app and keep the text/SF Symbol as the accessible status indicator.
    var mark: RoxSymbol {
        switch self {
        case .working: return .play
        case .uploading: return .up
        case .downloading: return .down
        default: return .r
        }
    }

    var symbol: String {
        switch self {
        case .idle: return "circle"
        case .working: return "waveform"
        case .waiting: return "bell"
        case .decision: return "questionmark.bubble"
        case .uploading: return "arrow.up"
        case .downloading: return "arrow.down"
        case .success: return "checkmark"
        case .failure: return "exclamationmark.triangle"
        }
    }
}

private struct Mark: View {
    let size: CGFloat
    let status: RoxStatus?

    var body: some View {
        RoxSpatialGlyph(size: size * 1.55, symbol: status?.phase.mark ?? .r)
            .frame(width: size, height: size)
            .accessibilityHidden(true)
    }
}

private struct Detail: View {
    let status: RoxStatus?

    var body: some View {
        if let percent = status?.percent {
            Text("\(percent)%").monospacedDigit().privacySensitive()
        } else if let agents = status?.agents {
            Label("\(agents)", systemImage: "person.2").monospacedDigit().privacySensitive()
        }
    }
}

private struct StatusLine: View {
    let status: RoxStatus?

    var body: some View {
        HStack(spacing: 5) {
            Image(systemName: status?.phase.symbol ?? "clock").accessibilityHidden(true)
            Text(status?.phase.title ?? "No recent activity")
                .lineLimit(1).minimumScaleFactor(0.7)
        }
    }
}

private struct RoxEntry: TimelineEntry {
    let date: Date
    let status: RoxStatus?
}

private struct StatusProvider: TimelineProvider {
    func placeholder(in context: Context) -> RoxEntry {
        let now = Date()
        return RoxEntry(date: now, status: RoxStatus(.working, at: now))
    }

    func getSnapshot(in context: Context, completion: @escaping (RoxEntry) -> Void) {
        let now = Date()
        completion(context.isPreview ? placeholder(in: context) :
                   RoxEntry(date: now, status: RoxWidgetStore.read(at: now)))
    }

    func getTimeline(in context: Context, completion: @escaping (Timeline<RoxEntry>) -> Void) {
        let now = Date()
        let status = RoxWidgetStore.read(at: now)
        var entries = [RoxEntry(date: now, status: status)]
        if let status {
            entries.append(RoxEntry(date: status.expiresAt, status: nil))
        }
        // The next host report reloads this timeline. No polling.
        completion(Timeline(entries: entries, policy: .never))
    }
}

private struct WidgetFace: View {
    @Environment(\.widgetFamily) private var family
    @Environment(\.widgetRenderingMode) private var rendering
    @Environment(\.showsWidgetContainerBackground) private var background
    let status: RoxStatus?

    var body: some View {
        let material = status?.material ?? .clear
        let full = family == .systemSmall && rendering == .fullColor && background
        Group {
            if family == .accessoryRectangular {
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 4) {
                        Mark(size: 16, status: status)
                        Text("Rox").bold()
                        Spacer(minLength: 2)
                        Detail(status: status).font(.caption2)
                    }
                    StatusLine(status: status).font(.caption)
                }
            } else {
                VStack(alignment: .leading, spacing: 5) {
                    HStack {
                        if full {
                            RoxSpatialMark(size: 36, material: material, symbol: status?.phase.mark ?? .r)
                                .accessibilityHidden(true)
                        } else {
                            Mark(size: 36, status: status)
                        }
                        Spacer()
                        Text("Rox").font(.headline)
                    }
                    Spacer(minLength: 2)
                    StatusLine(status: status).font(.headline)
                    Detail(status: status).font(.caption)
                    if let fraction = status?.fraction {
                        ProgressView(value: fraction).privacySensitive()
                    }
                }
            }
        }
        .foregroundStyle(full ? (status?.phase == .failure ? Ice.attention : material.glassInk) : Color.primary)
        .tint(full ? material.glassInk : Color.primary)
        .containerBackground(for: .widget) {
            material.glassBackground
        }
    }
}

private struct RoxStatusWidget: Widget {
    var body: some WidgetConfiguration {
        StaticConfiguration(kind: RoxStatus.kind, provider: StatusProvider()) { entry in
            WidgetFace(status: entry.status)
                .widgetURL((entry.status?.phase ?? .idle).destination)
        }
        .configurationDisplayName("Rox")
        .description("View agent and transfer status.")
        .supportedFamilies([.systemSmall, .accessoryRectangular])
    }
}

private struct RoxLiveActivity: Widget {
    var body: some WidgetConfiguration {
        ActivityConfiguration(for: RoxActivity.self) { context in
            let status = context.isStale ? nil : context.state
            let material = status?.material ?? .clear
            HStack(spacing: 14) {
                RoxSpatialMark(size: 44, material: material, symbol: status?.phase.mark ?? .r)
                    .accessibilityHidden(true)
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text("Rox").font(.headline)
                        Spacer()
                        Detail(status: status).font(.subheadline)
                    }
                    StatusLine(status: status).font(.subheadline)
                    if let fraction = status?.fraction {
                        ProgressView(value: fraction).tint(material.glassInk).privacySensitive()
                    }
                }
            }
            .padding(16)
            .foregroundStyle(material.glassInk)
            .background(material.glassBackground)
            .activityBackgroundTint(Ice.paper)
            .widgetURL((status?.phase ?? .idle).destination)
            .activitySystemActionForegroundColor(material.glassInk)
        } dynamicIsland: { context in
            let status = context.isStale ? nil : context.state
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    HStack { Mark(size: 22, status: status); Text("Rox").bold() }.foregroundStyle(Ice.paper)
                }
                DynamicIslandExpandedRegion(.trailing) {
                    Detail(status: status).foregroundStyle(Ice.rim)
                }
                DynamicIslandExpandedRegion(.bottom) {
                    VStack(alignment: .leading, spacing: 8) {
                        HStack {
                            StatusLine(status: status)
                            Spacer()
                            if let url = (status?.phase ?? .idle).destination {
                                Link(destination: url) {
                                    Label("Open", systemImage: "arrow.up.right")
                                }
                                .foregroundStyle(Ice.rim)
                            }
                        }
                        if let fraction = status?.fraction {
                            ProgressView(value: fraction).tint(Ice.rim).privacySensitive()
                        }
                    }
                    .frame(maxWidth: .infinity, alignment: .leading)
                }
            } compactLeading: {
                Mark(size: 20, status: status).foregroundStyle(Ice.paper)
            } compactTrailing: {
                if let percent = status?.percent {
                    Text("\(percent)%").font(.caption2).monospacedDigit().privacySensitive()
                } else {
                    Image(systemName: status?.phase.symbol ?? "clock")
                        .accessibilityLabel(Text(status?.phase.title ?? "No recent activity"))
                }
            } minimal: {
                Mark(size: 18, status: status).foregroundStyle(Ice.paper).accessibilityHidden(false)
                    .accessibilityLabel(Text("Rox"))
            }
            .keylineTint(Ice.rim)
            .widgetURL((status?.phase ?? .idle).destination)
        }
    }
}
