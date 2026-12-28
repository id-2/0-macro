import Foundation
import RoxActivityModel
import XCTest

final class RoxActivityTests: XCTestCase {
    let now = Date(timeIntervalSince1970: 1_800_000_000)

    func testNoDetailsByDefaultAndNoDetailsInAlerts() throws {
        let status = RoxStatus(.working, at: now)
        let object = try XCTUnwrap(JSONSerialization.jsonObject(
            with: JSONEncoder().encode(status)) as? [String: Any])
        XCTAssertEqual(Set(object.keys), ["phase", "material", "observedAt"])
        let alert = RoxStatus(.decision, at: now, agents: 8, percent: 42)
        XCTAssertNil(alert.agents)
        XCTAssertNil(alert.percent)
        XCTAssertEqual(alert.phase.destination?.query, "activity=waiting")
    }

    func testNeverInventOrClampProgress() {
        XCTAssertNil(RoxStatus(.working, at: now, agents: -1).agents)
        XCTAssertNil(RoxStatus(.uploading, at: now, percent: 101).fraction)
        XCTAssertNil(RoxStatus(.downloading, at: now, percent: -1).fraction)
        XCTAssertEqual(RoxStatus(.uploading, at: now, percent: 0).fraction, 0)
        let full = RoxStatus(.uploading, at: now, percent: 100)
        XCTAssertEqual(full.fraction, 1)
        XCTAssertTrue(full.phase.ongoing)
    }

    func testFreshnessBoundsAndTerminalExpiry() {
        let status = RoxStatus(.waiting, at: now)
        XCTAssertFalse(status.isFresh(at: now.addingTimeInterval(-1)))
        XCTAssertTrue(status.isFresh(at: now.addingTimeInterval(299)))
        XCTAssertFalse(status.isFresh(at: now.addingTimeInterval(300)))
        XCTAssertFalse(RoxStatus(.failure, at: now).isFresh(at: now.addingTimeInterval(60)))
    }

    func testReloadOnConsentWithdrawalWhileProgressIsCoalesced() {
        let old = RoxStatus(.uploading, at: now, percent: 1)
        let next = now.addingTimeInterval(1)
        XCTAssertFalse(RoxStatus(.uploading, at: next, percent: 8).needsReload(after: old))
        XCTAssertTrue(RoxStatus(.uploading, at: next).needsReload(after: old))
        XCTAssertTrue(RoxStatus(.waiting, at: next).needsReload(after: old))
        XCTAssertTrue(RoxStatus(.uploading, at: now.addingTimeInterval(60), percent: 9)
            .needsReload(after: old))
    }
}
