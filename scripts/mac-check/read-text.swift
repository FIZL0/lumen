// Reads text in a picture with macOS's text recognition, for scripts/everyday-tasks-check.sh.
//
// Usage: read-text PICTURE        prints every line of text found, top to bottom
//        read-text PICTURE pin WIDTH   prints the four digits in the PIN boxes of lumen's Pairing sheet; WIDTH is
//                                      the window's width in points
//
// The boxes lie across the middle of the window, 60 points wide and 70 apart, and nothing else there is so high: each
// digit is cut out of its box and the four are put side by side, as single digits far apart read badly.
// Exit status 1 when there is no PIN to read. The PIN goes to stdout only: the script never logs it.
import CoreGraphics
import Foundation
import ImageIO
import Vision

func stop(_ why: String) -> Never {
    FileHandle.standardError.write("read-text: \(why)\n".data(using: .utf8)!)
    exit(1)
}

func lines(_ image: CGImage) -> [(text: String, box: CGRect)] {
    let request = VNRecognizeTextRequest()
    request.recognitionLevel = .accurate
    request.usesLanguageCorrection = false
    request.recognitionLanguages = ["en-US"]
    do { try VNImageRequestHandler(cgImage: image).perform([request]) } catch { stop("\(error)") }
    return (request.results ?? [])
        .compactMap { r in r.topCandidates(1).first.map { (text: $0.string, box: r.boundingBox) } }
        .sorted { $0.box.maxY > $1.box.maxY }
}

let args = CommandLine.arguments
guard args.count >= 2,
      let file = CGImageSourceCreateWithURL(URL(fileURLWithPath: args[1]) as CFURL, nil),
      let image = CGImageSourceCreateImageAtIndex(file, 0, nil) else { stop("no picture") }

if args.count < 3 {
    for line in lines(image) { print(line.text) }
    exit(0)
}

// The sheet says "Waiting for the computer" just below the boxes: the boxes are found from it.
guard let below = lines(image).first(where: { $0.text.contains("Waiting for the") }) else { stop("no Pairing sheet") }
guard args.count >= 4, let points = Double(args[3]) else { stop("no window width") }
let scale = Double(image.width) / points // pixels in a point: 2 on a Retina screen
let top = (1 - below.box.maxY) * Double(image.height)
// The boxes' middle is 54 points above the top of the words.
let middle = top - 54 * scale
let centre = Double(image.width) / 2
let cut = CGSize(width: 40 * scale, height: 56 * scale)
let zoom = 3.0
let strip = CGSize(width: cut.width * 4 * zoom, height: cut.height * zoom)
guard let context = CGContext(data: nil, width: Int(strip.width), height: Int(strip.height), bitsPerComponent: 8,
                              bytesPerRow: 0, space: CGColorSpaceCreateDeviceRGB(),
                              bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue) else { stop("no context") }
for i in 0..<4 {
    let x = centre + (Double(i) - 1.5) * 70 * scale - cut.width / 2
    guard let digit = image.cropping(to: CGRect(origin: CGPoint(x: x, y: middle - cut.height / 2), size: cut)) else {
        stop("a box is outside the picture")
    }
    context.draw(digit, in: CGRect(x: Double(i) * cut.width * zoom, y: 0, width: cut.width * zoom, height: strip.height))
}
guard let joined = context.makeImage() else { stop("no strip") }
let pin = lines(joined).sorted { $0.box.minX < $1.box.minX }.map { $0.text }.joined().filter { $0.isASCII && $0.isNumber }
guard pin.count == 4 else { stop("read \(pin.count) digits, not 4") }
print(pin)
