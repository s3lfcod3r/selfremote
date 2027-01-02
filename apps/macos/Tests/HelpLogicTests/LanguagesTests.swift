import Foundation
import XCTest
@testable import HelpLogic

final class LanguagesTests: XCTestCase {
    private static let root = URL(fileURLWithPath: #filePath).deletingLastPathComponent()
        .appendingPathComponent("../../../..").standardizedFileURL
    private static func list(_ name: String) throws -> String {
        try String(contentsOf: root.appendingPathComponent("languages/\(name).tsv"), encoding: .utf8)
    }

    func testFollowsTheWishesOfTheSystem() {
        XCTAssertEqual(Languages.choose(["de-DE", "en-US"]), "de")
        XCTAssertEqual(Languages.choose(["pt-BR"]), "pt")
        XCTAssertEqual(Languages.choose(["tr-TR", "fr-CA", "en"]), "fr")
        XCTAssertEqual(Languages.choose(["tr-TR"]), "en")
        XCTAssertEqual(Languages.choose([]), "en")
    }

    func testValuesArePutInOnce() {
        let english = Languages(wishes: ["en"], list: nil)
        XCTAssertEqual(english.pick("", "{1} of {0} {7} {a} {", ["{1}", 2]), "2 of {1} {7} {a} {")
    }

    func testUnknownTextStaysEnglish() throws {
        XCTAssertEqual(Languages(wishes: ["fr"], list: try Self.list("help-mac")).pick("Quatsch", "Nonsense"), "Nonsense")
    }

    /// Every pair of texts in the source has to be in the list, in all languages.
    func testEveryTextIsTranslated() throws {
        let pair = try NSRegularExpression(pattern: #"pick\(\s*"([^"]*)",\s*"([^"]*)""#)
        for (name, files) in [("help-mac", ["Hilfe/Texts.swift"]), ("admin-mac", ["Admin/Texts.swift", "Admin/AssistTexts.swift"])] {
            let list = try Self.list(name)
            for line in list.split(separator: "\n") {
                XCTAssertEqual(line.split(separator: "\t").count, Languages.columns.count, String(line))
            }
            let known = Set(list.split(separator: "\n").map { $0.split(separator: "\t").prefix(2).joined(separator: "\t") })
            var count = 0
            for file in files {
                let source = try String(contentsOf: Self.root.appendingPathComponent("apps/macos/Sources/\(file)"), encoding: .utf8)
                for match in pair.matches(in: source, range: NSRange(source.startIndex..., in: source)) {
                    let texts = (1...2).map { String(source[Range(match.range(at: $0), in: source)!]) }
                    count += 1
                    XCTAssertTrue(texts[0] == texts[1] || known.contains("\(texts[1])\t\(texts[0])"), "not translated: \(texts)")
                }
            }
            XCTAssertGreaterThan(count, 50)
        }
    }
}
