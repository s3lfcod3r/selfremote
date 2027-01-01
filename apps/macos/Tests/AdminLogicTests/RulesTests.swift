@testable import AdminLogic
import XCTest

final class RulesTests: XCTestCase {
    private let device = String(repeating: "ab", count: 32)
    private let now = Date(timeIntervalSince1970: 1_800_000_000)

    private func key(version: String = "v1", device: String, expires: String = "1900000000000", signature: Int = 128) -> Data {
        Data("\(version).\(device).\(expires).\(String(repeating: "c", count: signature))\n".utf8)
    }

    func testKeyFile() {
        XCTAssertEqual(KeyFile.judge(key(device: device), device: device, now: now), .plausible)
        XCTAssertEqual(KeyFile.judge(key(device: device.uppercased()), device: device, now: now), .plausible)
        XCTAssertEqual(KeyFile.judge(key(device: device, expires: "1700000000000"), device: device, now: now), .expired)
        XCTAssertEqual(KeyFile.judge(key(device: String(repeating: "cd", count: 32)), device: device, now: now), .otherDevice)
        let foreign = [
            key(version: "v2", device: device), key(device: "abc"), key(device: device, expires: "soon"), key(device: device, signature: 10),
            // The bare key of a server must be refused before the core sees it.
            Data(device.utf8), Data("{\"root\":\"\(device)\"}".utf8), Data([0xFF, 0xFE]), Data(), Data(repeating: 65, count: 5000),
        ]
        for file in foreign { XCTAssertEqual(KeyFile.judge(file, device: device, now: now), .notAKey) }
    }

    func testNumbers() {
        XCTAssertEqual(DeviceNumber.shown("123456789"), "123 456 789")
        XCTAssertEqual(DeviceNumber.shown("12 34-5"), "123 45")
        XCTAssertEqual(DeviceNumber.digits("1234567890123"), "123456789")
        XCTAssertTrue(DeviceNumber.isComplete(" 123 456 789 "))
        XCTAssertFalse(DeviceNumber.isComplete("12345678٩"), "only the digits a server gives out")
    }

    func testBook() throws {
        let file = FileManager.default.temporaryDirectory.appendingPathComponent("book-\(UUID().uuidString).json")
        defer { try? FileManager.default.removeItem(at: file) }
        XCTAssertEqual(DeviceBook.read(file), DeviceBook())
        var book = try XCTUnwrap(DeviceBook().saving(name: " Küche\n2 ", number: "123 456 789", id: "a"))
        book = try XCTUnwrap(book.saving(name: "Büro", number: "987654321", id: "b"))
        XCTAssertNil(book.saving(name: "x", number: "12"))
        XCTAssertNil(book.saving(name: "  ", number: "111111111"))
        XCTAssertEqual(book.devices.map(\.name), ["Büro", "Küche 2"])
        try book.write(file)
        XCTAssertEqual(DeviceBook.read(file), book)
        XCTAssertEqual(try FileManager.default.attributesOfItem(atPath: file.path)[.posixPermissions] as? Int, 0o600)
        XCTAssertEqual(book.saving(name: "Neu", number: "987654321")?.devices.count, 2, "the same number stays one entry")
        XCTAssertEqual(book.name(of: "123 456 789"), "Küche 2")
        XCTAssertEqual(book.removing(id: "a").devices.map(\.id), ["b"])
        XCTAssertEqual(DeviceBook.online(#"[{"id":"a","online":true,"via":"wan"},{"id":"b","online":false,"via":"offline"}]"#), ["a"])
        XCTAssertNil(DeviceBook.online("no"))
        try Data("{broken".utf8).write(to: file)
        XCTAssertNil(DeviceBook.read(file), "a broken file must not be taken for an empty one")
    }

    func testNews() {
        XCTAssertEqual(LineNews("awaiting consent"), .waiting)
        XCTAssertEqual(LineNews("connected to host: Büro-PC (局域网直连)"), .connected(name: "Büro-PC"))
        XCTAssertEqual(LineNews("connected to host: PC (alt)"), .connected(name: "PC (alt)"))
        XCTAssertEqual(LineNews("connect failed: pairing rejected: consent-denied"), .failed(.declined))
        XCTAssertEqual(LineNews("connect failed: consent-timeout"), .failed(.noReply))
        XCTAssertEqual(LineNews("connect failed: consent-busy"), .failed(.busy))
        XCTAssertEqual(LineNews("connect failed: 设备代码不存在或访问密码错误"), .failed(.unknownNumber))
        XCTAssertEqual(LineNews("connect failed: something"), .failed(.unreachable))
        XCTAssertEqual(LineNews("disconnected from host"), .lost)
        XCTAssertEqual(LineNews("session ended by host"), .ended)
        XCTAssertEqual(LineNews("resolving"), .step)
    }

    func testResume() {
        XCTAssertEqual([0, 1, 2, 3, 9].map(Resume.pause(before:)), [0.5, 1, 2, 4, 4])
        XCTAssertTrue(Resume.goesOn(after: .unreachable, lostFor: 100))
        XCTAssertFalse(Resume.goesOn(after: .unreachable, lostFor: 120))
        XCTAssertFalse(Resume.goesOn(after: .declined, lostFor: 1))
    }

    func testEvents() throws {
        let json = #"{"type":"fs_response","req_id":7,"ok":true,"error":"","result_json":{"path":"C:\\","entries":[{"name":"a","path":"C:\\a","is_dir":true,"is_symlink":false,"size":0,"modified_ms":1}]}}"#
        let event = try XCTUnwrap(AdminEvent.decode(Data(json.utf8)))
        XCTAssertEqual(event.reqId, 7)
        XCTAssertEqual(event.resultJson?.entries?.first?.isDir, true)
        XCTAssertEqual(AdminEvent.decode(Data(#"{"type":"host_state","can_control":false}"#.utf8))?.canControl, false)
        XCTAssertNil(AdminEvent.decode(Data("[]".utf8)))
    }

    func testFileNames() {
        XCTAssertEqual(FileRules.freeName("a.txt", taken: ["A.TXT", "a (2).txt"]), "a (3).txt")
        XCTAssertEqual(FileRules.freeName(".profile", taken: [".profile"]), ".profile (2)")
        XCTAssertEqual(FileRules.freeName("new", taken: []), "new")
        for name in ["../../x", "/etc/hosts", "a\\b", "..", "", "a\nb", "a:b"] {
            let local = FileRules.localName(name)
            XCTAssertFalse(local.contains("/") || local.contains("\n") || local.contains(":") || [".", "..", ""].contains(local), local)
        }
        XCTAssertLessThanOrEqual(FileRules.localName(String(repeating: "ü", count: 400)).utf8.count, 240)
        XCTAssertEqual(FileRules.join("C:\\", "a", separator: "\\"), "C:\\a")
        XCTAssertEqual(FileRules.join("/home", "a", separator: "/"), "/home/a")
        XCTAssertEqual(FileRules.shown(#"\\?\C:\Daten"#), #"C:\Daten"#)
        XCTAssertEqual(FileRules.shown(#"\\?\UNC\pc\a"#), #"\\pc\a"#)
        XCTAssertTrue(FileRules.isAsking("awaiting-consent") && !FileRules.isAsking("consent-denied"))
    }
}
