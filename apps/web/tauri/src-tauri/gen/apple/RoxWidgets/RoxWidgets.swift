import ActivityKit
import RoxActivityModel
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
    static let ink = Color(red: 50 / 255, green: 79 / 255, blue: 104 / 255)
    static let rim = Color(red: 190 / 255, green: 219 / 255, blue: 240 / 255)
    static let attention = Color(red: 163 / 255, green: 57 / 255, blue: 87 / 255)
}

private extension RoxMaterial {
    var surface: [Color] {
        switch self {
        case .titanium: return [.white, Ice.paper, Ice.rim]
        case .clear: return [.white, Ice.rim, .white, Ice.paper]
        case .frost: return [Ice.paper, .white, Ice.paper, Ice.rim]
        case .prism: return [Color(red: 0.79, green: 0.82, blue: 1), .white,
                             Color(red: 0.69, green: 0.94, blue: 0.98)]
        }
    }

    var background: LinearGradient {
        LinearGradient(colors: surface, startPoint: .topLeading, endPoint: .bottomTrailing)
    }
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
    var tile = false

    var body: some View {
        Image(tile ? "LaunchMark" : "CallMark")
            .renderingMode(tile ? .original : .template)
            .resizable().scaledToFit()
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
        let full = family == .systemSmall && rendering == .fullColor && background
        Group {
            if family == .accessoryRectangular {
                VStack(alignment: .leading, spacing: 3) {
                    HStack(spacing: 4) {
                        Mark(size: 16)
                        Text("Rox").bold()
                        Spacer(minLength: 2)
                        Detail(status: status).font(.caption2)
                    }
                    StatusLine(status: status).font(.caption)
                }
            } else {
                VStack(alignment: .leading, spacing: 5) {
                    HStack {
                        Mark(size: 36, tile: full)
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
        .foregroundStyle(full ? (status?.phase == .failure ? Ice.attention : Ice.ink) : Color.primary)
        .tint(full ? Ice.ink : Color.primary)
        .containerBackground(for: .widget) {
            (status?.material ?? .titanium).background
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
            HStack(spacing: 14) {
                Mark(size: 44, tile: true)
                VStack(alignment: .leading, spacing: 6) {
                    HStack {
                        Text("Rox").font(.headline)
                        Spacer()
                        Detail(status: status).font(.subheadline)
                    }
                    StatusLine(status: status).font(.subheadline)
                    if let fraction = status?.fraction {
                        ProgressView(value: fraction).tint(Ice.ink).privacySensitive()
                    }
                }
            }
            .padding(16)
            .foregroundStyle(Ice.ink)
            .background((status?.material ?? .titanium).background)
            .activityBackgroundTint(Ice.paper)
            .widgetURL((status?.phase ?? .idle).destination)
            .activitySystemActionForegroundColor(Ice.ink)
        } dynamicIsland: { context in
            let status = context.isStale ? nil : context.state
            return DynamicIsland {
                DynamicIslandExpandedRegion(.leading) {
                    HStack { Mark(size: 22); Text("Rox").bold() }.foregroundStyle(Ice.paper)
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
                Mark(size: 20).foregroundStyle(Ice.paper)
            } compactTrailing: {
                if let percent = status?.percent {
                    Text("\(percent)%").font(.caption2).monospacedDigit().privacySensitive()
                } else {
                    Image(systemName: status?.phase.symbol ?? "clock")
                        .accessibilityLabel(Text(status?.phase.title ?? "No recent activity"))
                }
            } minimal: {
                Mark(size: 18).foregroundStyle(Ice.paper).accessibilityHidden(false)
                    .accessibilityLabel(Text("Rox"))
            }
            .keylineTint(Ice.rim)
            .widgetURL((status?.phase ?? .idle).destination)
        }
    }
}
