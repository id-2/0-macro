import Foundation
#if os(iOS)
import ActivityKit
#endif

/// No names, text, identifiers or file paths cross into the shared container.
public enum RoxPhase: String, Codable, Hashable, Sendable {
    case idle, working, waiting, decision, uploading, downloading, success, failure

    public var ongoing: Bool {
        switch self {
        case .working, .waiting, .decision, .uploading, .downloading: return true
        case .idle, .success, .failure: return false
        }
    }

    /// Resolve a session in the authenticated app only, when the user taps.
    public var destination: URL? {
        switch self {
        case .decision: return URL(string: "rox:///app/agents?activity=waiting")
        case .failure: return URL(string: "rox:///app/agents?activity=failed")
        default: return URL(string: "rox:///app/agents")
        }
    }
}

public enum RoxMaterial: String, Codable, Hashable, Sendable {
    case clear, frost, prism

    // App Group snapshots and Live Activities can survive a native upgrade.
    public init(from decoder: Decoder) throws {
        let value = try decoder.singleValueContainer()
        let name = try value.decode(String.self)
        if name == "titanium" {
            self = .clear
        } else if let material = Self(rawValue: name) {
            self = material
        } else {
            throw DecodingError.dataCorruptedError(in: value, debugDescription: "Unknown Rox material")
        }
    }
}

public struct RoxStatus: Codable, Hashable, Sendable {
    public static let kind = "RoxStatusWidget"
    public let phase: RoxPhase
    public let material: RoxMaterial
    public let observedAt: Date
    public let agents: Int?
    public let percent: Int?

    public init(_ phase: RoxPhase, at now: Date, material: RoxMaterial = .clear,
                agents: Int? = nil, percent: Int? = nil) {
        self.phase = phase
        self.observedAt = now
        self.material = material
        self.agents = phase == .working ? agents.flatMap { (1...65535).contains($0) ? $0 : nil } : nil
        let measurable = phase == .uploading || phase == .downloading ||
            (phase == .working && agents == 1)
        self.percent = measurable ? percent.flatMap { (0...100).contains($0) ? $0 : nil } : nil
    }

    // Synthesized Decodable would bypass the initializer and restore hidden
    // measurements from a stale snapshot or an earlier version of the host.
    public init(from decoder: Decoder) throws {
        let values = try decoder.container(keyedBy: CodingKeys.self)
        self.init(
            try values.decode(RoxPhase.self, forKey: .phase),
            at: try values.decode(Date.self, forKey: .observedAt),
            material: try values.decode(RoxMaterial.self, forKey: .material),
            agents: try values.decodeIfPresent(Int.self, forKey: .agents),
            percent: try values.decodeIfPresent(Int.self, forKey: .percent)
        )
    }

    public var fraction: Double? { percent.map { Double($0) / 100 } }
    public var expiresAt: Date { observedAt.addingTimeInterval(phase.ongoing ? 300 : 60) }

    public func isFresh(at now: Date) -> Bool {
        observedAt <= now && now < expiresAt
    }

    // Keep continuous transfers within the widget refresh budget. Privacy
    // changes, phase changes and theme choices always invalidate the timeline.
    public func needsReload(after old: RoxStatus?) -> Bool {
        guard let old, old.isFresh(at: observedAt), old.phase == phase,
              old.material == material, old.agents == agents,
              (old.percent == nil) == (percent == nil) else { return true }
        return observedAt.timeIntervalSince(old.observedAt) >= 60
    }
}

#if os(iOS)
@available(iOS 17.0, *)
public struct RoxActivity: ActivityAttributes {
    public typealias ContentState = RoxStatus
    public init() {}
}

public enum RoxWidgetStore {
    public enum ConfigurationError: Error { case missingAppGroup }

    public static func fileURL() throws -> URL {
        guard let root = FileManager.default.containerURL(
            forSecurityApplicationGroupIdentifier: "group.com.rox.one"
        ) else { throw ConfigurationError.missingAppGroup }
        return root.appendingPathComponent("Library/Caches/rox-widget-status-v1.json")
    }

    public static func read(at now: Date) -> RoxStatus? {
        guard let url = try? fileURL(), let bytes = try? Data(contentsOf: url),
              let status = try? JSONDecoder().decode(RoxStatus.self, from: bytes),
              status.isFresh(at: now) else { return nil }
        return status
    }
}
#endif
