import HelpLogic
import XCTest

final class ServerBlockTests: XCTestCase {
    private let key = String(repeating: "ab", count: 32)

    private func block(_ address: String, _ root: String, rest: String = "") -> Data {
        let text = "SELFREMOTE-SERVER-1\n\(address)\n\(root)\n\(rest)"
        return Data(text.padding(toLength: ServerBlock.length, withPad: " ", startingAt: 0).utf8)
    }

    func testTakesPlainAddresses() {
        for (address, host) in [
            ("https://help.example.net", "help.example.net"), ("https://help.example.net:8443", "help.example.net"),
            ("http://10.1.2.3:8080", "10.1.2.3"), ("http://172.31.0.1", "172.31.0.1"), ("http://127.0.0.1:80", "127.0.0.1"),
        ] {
            let read = ServerBlock.parse(block(address, key))
            XCTAssertEqual(read?.address, address)
            XCTAssertEqual(read?.root, key)
            XCTAssertEqual(read?.host, host)
        }
    }

    func testRefusesEverythingElse() {
        for address in [
            "", "help.example.net", "http://help.example.net", "http://203.0.113.5:8080", "http://172.32.0.1", "ftp://10.1.2.3",
            "https://user@help.example.net", "https://help.example.net/path", "https://help.example.net/?a=b",
            "https://help.example.net#a", "https://", "https://a b", "http://10.1.2", "http://10.1.2.3.example.net", "javascript:1",
        ] {
            XCTAssertNil(ServerBlock.parse(block(address, key)), address)
        }
        for root in ["", "00", String(key.dropLast()), key + "a", String(repeating: "zz", count: 32)] {
            XCTAssertNil(ServerBlock.parse(block("https://help.example.net", root)), root)
        }
    }

    func testRefusesOtherShapes() {
        let good = block("https://help.example.net", key)
        XCTAssertNil(ServerBlock.parse(good.dropLast()))
        XCTAssertNil(ServerBlock.parse(good + Data([32])))
        XCTAssertNil(ServerBlock.parse(Data()))
        XCTAssertNil(ServerBlock.parse(block("https://help.example.net", key, rest: "more")))
        XCTAssertNil(ServerBlock.parse(Data(repeating: 32, count: ServerBlock.length)))
        var broken = good
        broken[broken.startIndex] = 0xFF
        XCTAssertNil(ServerBlock.parse(broken))
    }
}
