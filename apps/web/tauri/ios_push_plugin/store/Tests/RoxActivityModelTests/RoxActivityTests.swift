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

    func testLegacyMaterialKeepsStatusAndMeasurements() throws {
        let data = Data(#"{"phase":"uploading","observedAt":0,"material":"titanium","percent":31}"#.utf8)
        let status = try JSONDecoder().decode(RoxStatus.self, from: data)
        XCTAssertEqual(status.material, .clear)
        XCTAssertEqual(status.fraction, 0.31)
        XCTAssertEqual(String(decoding: try JSONEncoder().encode(status.material), as: UTF8.self), #""clear""#)
        XCTAssertThrowsError(try JSONDecoder().decode(RoxMaterial.self, from: Data(#""unknown""#.utf8)))
        let same = RoxStatus(.uploading, at: status.observedAt, percent: 31)
        XCTAssertFalse(same.needsReload(after: status))
        let changed = RoxStatus(.uploading, at: status.observedAt, material: .prism, percent: 31)
        XCTAssertTrue(changed.needsReload(after: status))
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
