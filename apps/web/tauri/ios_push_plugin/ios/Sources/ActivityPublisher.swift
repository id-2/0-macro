import ActivityKit
import Foundation
import RoxActivityModel
import Tauri
import UIKit
import WidgetKit

private struct ActivityArgs: Decodable {
    let phase: String
    let material: RoxMaterial?
    let agents: Int?
    let percent: Int?
    let startLive: Bool?
}

// Tauri installs the initialization script before the first WebView navigation.
// Plugin.load may already be too late to change that document's start scripts.
@_cdecl("rox_activity_available")
public func roxActivityAvailable() -> Int32 {
    guard #available(iOS 17.0, *), ActivityPublisher.embedded else { return 0 }
    return 1
}

extension NotificationsPlugin {
    func clearActivity() {
        guard #available(iOS 17.0, *), ActivityPublisher.embedded else { return }
        DispatchQueue.main.async { ActivityPublisher.enqueue(nil) }
    }

    @objc public func publishActivity(_ invoke: Invoke) throws {
        guard #available(iOS 17.0, *), ActivityPublisher.embedded else {
            invoke.reject("Activity display unavailable")
            return
        }
        let args = try invoke.parseArgs(ActivityArgs.self)
        let phase = RoxPhase(rawValue: args.phase)
        guard phase != nil || args.phase == "off" else {
            invoke.reject("Invalid activity phase")
            return
        }
        let status = phase.map {
            RoxStatus($0, at: Date(), material: args.material ?? .titanium,
                      agents: args.agents, percent: args.percent)
        }
        DispatchQueue.main.async {
            ActivityPublisher.enqueue(status, startLive: args.startLive == true, reply: invoke)
        }
    }
}

/// Keep asynchronous ActivityKit changes in order across sign-out and web bundle reloads.
@available(iOS 17.0, *)
@MainActor
private enum ActivityPublisher {
    nonisolated static var embedded: Bool {
        guard let url = Bundle.main.builtInPlugInsURL?.appendingPathComponent("RoxWidgets.appex")
        else { return false }
        return FileManager.default.fileExists(atPath: url.path)
    }

    private static var tail: Task<Void, Never>?
    private static var lastReload: RoxStatus?
    // Suppress restarts after the user dismisses a live card. A heartbeat,
    // theme change or foreground resume is still part of the same run.
    private static var liveRequested = false

    static func enqueue(_ status: RoxStatus?, startLive: Bool = false, reply: Invoke? = nil) {
        let prior = tail
        tail = Task {
            await prior?.value
            let fresh = status?.isFresh(at: Date()) == true ? status : nil
            // Even if the shared container is unavailable, end the live card on logout.
            let saved = Result { try save(fresh) }
            do {
                try await updateLive(fresh, start: startLive)
                try saved.get()
                reply?.resolve()
            } catch {
                reply?.reject("Unable to publish activity")
            }
        }
    }

    private static func save(_ status: RoxStatus?) throws {
        let url = try RoxWidgetStore.fileURL()
        if let status {
            try FileManager.default.createDirectory(at: url.deletingLastPathComponent(),
                                                    withIntermediateDirectories: true)
            try JSONEncoder().encode(status).write(to: url, options: [
                .atomic, .completeFileProtectionUntilFirstUserAuthentication
            ])
            guard status.needsReload(after: lastReload) else { return }
        } else {
            do {
                try FileManager.default.removeItem(at: url)
            } catch let error as CocoaError where error.code == .fileNoSuchFile {
                guard lastReload != nil else { return }
            }
        }
        lastReload = status
        WidgetCenter.shared.reloadTimelines(ofKind: RoxStatus.kind)
    }

    private static func updateLive(_ status: RoxStatus?, start: Bool) async throws {
        let activities = Activity<RoxActivity>.activities
        guard let status, status.phase.ongoing else {
            liveRequested = false
            for activity in activities {
                await activity.end(nil, dismissalPolicy: .immediate)
            }
            return
        }
        let content = ActivityContent(state: status, staleDate: status.expiresAt)
        if let existing = activities.first {
            liveRequested = true
            await existing.update(content)
        } else if start, !liveRequested, UIApplication.shared.applicationState == .active,
                  ActivityAuthorizationInfo().areActivitiesEnabled {
            _ = try Activity.request(attributes: RoxActivity(), content: content, pushType: nil)
            liveRequested = true
        }
    }
}
