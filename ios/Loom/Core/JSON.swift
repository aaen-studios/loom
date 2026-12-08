import Foundation

/// A JSON value, as the core's frames carry it. Reading a field that isn't there gives
/// `.null`, so `frame["message"]["id"].string` never fails, as serde_json's pointers
/// don't in the desktop app.
enum JSON: Sendable, Equatable {
    case null
    case bool(Bool)
    case number(Double)
    case string(String)
    case array([JSON])
    case object([String: JSON])

    init(parsing data: Data) throws {
        self = try data.withUnsafeBytes { raw in
            let buf = raw.bindMemory(to: UInt8.self)
            var p = JSONParser(buf: buf)
            let value = try p.parseRoot()
            return value
        }
    }

    subscript(key: String) -> JSON {
        if case .object(let o) = self { return o[key] ?? .null }
        return .null
    }

    var string: String? {
        if case .string(let s) = self { return s }
        return nil
    }

    /// The text of a string field, or "" when there's none.
    var text: String { string ?? "" }

    var int: Int? {
        if case .number(let n) = self { return Int(exactly: n.rounded()) }
        return nil
    }

    var double: Double? {
        if case .number(let n) = self { return n }
        return nil
    }

    var bool: Bool? {
        if case .bool(let b) = self { return b }
        return nil
    }

    var array: [JSON] {
        if case .array(let a) = self { return a }
        return []
    }

    var isNull: Bool { self == .null }

    var any: Any {
        switch self {
        case .null: return NSNull()
        case .bool(let b): return b
        case .number(let n):
            if let i = Int(exactly: n) { return i }
            return n
        case .string(let s): return s
        case .array(let a): return a.map(\.any)
        case .object(let o): return o.mapValues(\.any)
        }
    }

    /// The value as compact JSON text.
    var encoded: Data {
        (try? JSONSerialization.data(withJSONObject: any, options: [.fragmentsAllowed, .withoutEscapingSlashes])) ?? Data("null".utf8)
    }

    /// The value as JSON text, for a person to read (an approval's detail that isn't text).
    var pretty: String {
        let data = (try? JSONSerialization.data(withJSONObject: any, options: [.fragmentsAllowed, .prettyPrinted, .sortedKeys, .withoutEscapingSlashes])) ?? Data()
        return String(decoding: data, as: UTF8.self)
    }
}

extension JSON: ExpressibleByStringLiteral, ExpressibleByBooleanLiteral, ExpressibleByIntegerLiteral,
    ExpressibleByDictionaryLiteral, ExpressibleByArrayLiteral, ExpressibleByNilLiteral
{
    init(stringLiteral value: String) { self = .string(value) }
    init(booleanLiteral value: Bool) { self = .bool(value) }
    init(integerLiteral value: Int) { self = .number(Double(value)) }
    init(dictionaryLiteral elements: (String, JSON)...) {
        self = .object(Dictionary(elements, uniquingKeysWith: { _, b in b }))
    }
    init(arrayLiteral elements: JSON...) { self = .array(elements) }
    init(nilLiteral: ()) { self = .null }
}

extension JSON {
    init(_ s: String) { self = .string(s) }
    init(_ i: Int) { self = .number(Double(i)) }
    init(_ b: Bool) { self = .bool(b) }
    init(_ a: [String]) { self = .array(a.map(JSON.string)) }
}

/// Direct UTF-8 JSON parser into `JSON`, avoiding `JSONSerialization`'s Objective-C
/// object graph allocation and bridging overhead.
private struct JSONParser {
    let buf: UnsafeBufferPointer<UInt8>
    var i: Int = 0
    var depth: Int = 0

    private static let maxDepth = 512

    mutating func parseRoot() throws -> JSON {
        skipWhitespace()
        let v = try parseValue()
        skipWhitespace()
        guard i == buf.count else { throw CocoaError(.propertyListReadCorrupt) }
        return v
    }

    private mutating func skipWhitespace() {
        while i < buf.count {
            switch buf[i] {
            case 0x20, 0x09, 0x0A, 0x0D: i += 1
            default: return
            }
        }
    }

    private mutating func parseValue() throws -> JSON {
        guard i < buf.count else { throw CocoaError(.propertyListReadCorrupt) }
        switch buf[i] {
        case 0x7B: return try parseObject() // '{'
        case 0x5B: return try parseArray()  // '['
        case 0x22: return .string(try parseString()) // '"'
        case 0x74: // 't'
            guard i + 4 <= buf.count,
                  buf[i + 1] == 0x72, buf[i + 2] == 0x75, buf[i + 3] == 0x65 else {
                throw CocoaError(.propertyListReadCorrupt)
            }
            i += 4
            return .bool(true)
        case 0x66: // 'f'
            guard i + 5 <= buf.count,
                  buf[i + 1] == 0x61, buf[i + 2] == 0x6C, buf[i + 3] == 0x73, buf[i + 4] == 0x65 else {
                throw CocoaError(.propertyListReadCorrupt)
            }
            i += 5
            return .bool(false)
        case 0x6E: // 'n'
            guard i + 4 <= buf.count,
                  buf[i + 1] == 0x75, buf[i + 2] == 0x6C, buf[i + 3] == 0x6C else {
                throw CocoaError(.propertyListReadCorrupt)
            }
            i += 4
            return .null
        case 0x2D, 0x30...0x39:
            return .number(try parseNumber())
        default:
            throw CocoaError(.propertyListReadCorrupt)
        }
    }

    private mutating func parseObject() throws -> JSON {
        depth += 1
        guard depth <= Self.maxDepth else { throw CocoaError(.propertyListReadCorrupt) }
        defer { depth -= 1 }
        i += 1 // '{'
        skipWhitespace()
        var out: [String: JSON] = [:]
        if i < buf.count, buf[i] == 0x7D { // '}'
            i += 1
            return .object(out)
        }
        while true {
            skipWhitespace()
            guard i < buf.count, buf[i] == 0x22 else { throw CocoaError(.propertyListReadCorrupt) }
            let key = try parseString()
            skipWhitespace()
            guard i < buf.count, buf[i] == 0x3A else { throw CocoaError(.propertyListReadCorrupt) } // ':'
            i += 1
            skipWhitespace()
            out[key] = try parseValue()
            skipWhitespace()
            guard i < buf.count else { throw CocoaError(.propertyListReadCorrupt) }
            if buf[i] == 0x2C { // ','
                i += 1
                continue
            }
            if buf[i] == 0x7D { // '}'
                i += 1
                return .object(out)
            }
            throw CocoaError(.propertyListReadCorrupt)
        }
    }

    private mutating func parseArray() throws -> JSON {
        depth += 1
        guard depth <= Self.maxDepth else { throw CocoaError(.propertyListReadCorrupt) }
        defer { depth -= 1 }
        i += 1 // '['
        skipWhitespace()
        var out: [JSON] = []
        if i < buf.count, buf[i] == 0x5D { // ']'
            i += 1
            return .array(out)
        }
        while true {
            skipWhitespace()
            out.append(try parseValue())
            skipWhitespace()
            guard i < buf.count else { throw CocoaError(.propertyListReadCorrupt) }
            if buf[i] == 0x2C { // ','
                i += 1
                continue
            }
            if buf[i] == 0x5D { // ']'
                i += 1
                return .array(out)
            }
            throw CocoaError(.propertyListReadCorrupt)
        }
    }

    private mutating func parseString() throws -> String {
        i += 1 // '"'
        let start = i
        // Fast path: scan for closing quote with no backslash escapes.
        while i < buf.count {
            let b = buf[i]
            if b == 0x22 { // '"'
                let s = String(decoding: buf[start..<i], as: UTF8.self)
                i += 1
                return s
            }
            if b == 0x5C { break } // '\\'
            if b < 0x20 { throw CocoaError(.propertyListReadCorrupt) }
            i += 1
        }
        guard i < buf.count else { throw CocoaError(.propertyListReadCorrupt) }
        var bytes: [UInt8] = []
        bytes.reserveCapacity((i - start) + 16)
        if i > start { bytes.append(contentsOf: buf[start..<i]) }
        while i < buf.count {
            let b = buf[i]
            if b == 0x22 {
                i += 1
                return String(decoding: bytes, as: UTF8.self)
            }
            if b == 0x5C {
                i += 1
                guard i < buf.count else { throw CocoaError(.propertyListReadCorrupt) }
                let esc = buf[i]
                i += 1
                switch esc {
                case 0x22: bytes.append(0x22)
                case 0x5C: bytes.append(0x5C)
                case 0x2F: bytes.append(0x2F)
                case 0x62: bytes.append(0x08)
                case 0x66: bytes.append(0x0C)
                case 0x6E: bytes.append(0x0A)
                case 0x72: bytes.append(0x0D)
                case 0x74: bytes.append(0x09)
                case 0x75:
                    let u1 = try parseHex4()
                    let scalar: Unicode.Scalar
                    if (0xD800...0xDBFF).contains(u1) {
                        guard i + 2 <= buf.count, buf[i] == 0x5C, buf[i + 1] == 0x75 else {
                            throw CocoaError(.propertyListReadCorrupt)
                        }
                        i += 2
                        let u2 = try parseHex4()
                        guard (0xDC00...0xDFFF).contains(u2) else {
                            throw CocoaError(.propertyListReadCorrupt)
                        }
                        let code = 0x10000 + ((UInt32(u1 - 0xD800) << 10) | UInt32(u2 - 0xDC00))
                        guard let sc = Unicode.Scalar(code) else { throw CocoaError(.propertyListReadCorrupt) }
                        scalar = sc
                    } else {
                        guard let sc = Unicode.Scalar(UInt32(u1)) else { throw CocoaError(.propertyListReadCorrupt) }
                        scalar = sc
                    }
                    for byte in scalar.utf8 { bytes.append(byte) }
                default:
                    throw CocoaError(.propertyListReadCorrupt)
                }
            } else if b < 0x20 {
                throw CocoaError(.propertyListReadCorrupt)
            } else {
                let runStart = i
                i += 1
                while i < buf.count {
                    let c = buf[i]
                    if c == 0x22 || c == 0x5C || c < 0x20 { break }
                    i += 1
                }
                bytes.append(contentsOf: buf[runStart..<i])
            }
        }
        throw CocoaError(.propertyListReadCorrupt)
    }

    private mutating func parseHex4() throws -> UInt16 {
        guard i + 4 <= buf.count else { throw CocoaError(.propertyListReadCorrupt) }
        var out: UInt16 = 0
        for _ in 0..<4 {
            let b = buf[i]
            i += 1
            let digit: UInt16
            if b >= 0x30 && b <= 0x39 {
                digit = UInt16(b - 0x30)
            } else if b >= 0x41 && b <= 0x46 {
                digit = UInt16(b - 0x41 + 10)
            } else if b >= 0x61 && b <= 0x66 {
                digit = UInt16(b - 0x61 + 10)
            } else {
                throw CocoaError(.propertyListReadCorrupt)
            }
            out = (out << 4) | digit
        }
        return out
    }

    private mutating func parseNumber() throws -> Double {
        let start = i
        var neg = false
        if buf[i] == 0x2D { // '-'
            neg = true
            i += 1
            guard i < buf.count else { throw CocoaError(.propertyListReadCorrupt) }
        }
        var intVal: UInt64 = 0
        var digits = 0
        if buf[i] == 0x30 {
            i += 1
            digits = 1
        } else if buf[i] >= 0x31 && buf[i] <= 0x39 {
            while i < buf.count, buf[i] >= 0x30 && buf[i] <= 0x39 {
                if digits < 15 {
                    intVal = intVal &* 10 &+ UInt64(buf[i] - 0x30)
                }
                digits += 1
                i += 1
            }
        } else {
            throw CocoaError(.propertyListReadCorrupt)
        }
        var isFloat = false
        if i < buf.count, buf[i] == 0x2E { // '.'
            isFloat = true
            i += 1
            let fracStart = i
            while i < buf.count, buf[i] >= 0x30 && buf[i] <= 0x39 { i += 1 }
            guard i > fracStart else { throw CocoaError(.propertyListReadCorrupt) }
        }
        if i < buf.count, buf[i] == 0x65 || buf[i] == 0x45 { // 'e' / 'E'
            isFloat = true
            i += 1
            if i < buf.count, buf[i] == 0x2B || buf[i] == 0x2D { i += 1 }
            let expStart = i
            while i < buf.count, buf[i] >= 0x30 && buf[i] <= 0x39 { i += 1 }
            guard i > expStart else { throw CocoaError(.propertyListReadCorrupt) }
        }
        if !isFloat && digits <= 15 {
            return neg ? -Double(intVal) : Double(intVal)
        }
        let s = String(decoding: buf[start..<i], as: UTF8.self)
        guard let d = Double(s) else { throw CocoaError(.propertyListReadCorrupt) }
        return d
    }
}
