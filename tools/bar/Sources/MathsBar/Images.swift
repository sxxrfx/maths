import AppKit
import CryptoKit
import SwiftUI

/// Book covers and video thumbnails, fetched once and kept on disk.
@MainActor
final class ImageLoader {
    static let shared = ImageLoader()

    private let memory = NSCache<NSString, NSImage>()
    private var loading: [String: Task<NSImage?, Never>] = [:]
    private let directory: URL = {
        let caches = FileManager.default.urls(for: .cachesDirectory, in: .userDomainMask)[0]
        let directory = caches.appendingPathComponent("local.maths.bar/images", isDirectory: true)
        try? FileManager.default.createDirectory(at: directory, withIntermediateDirectories: true)
        return directory
    }()

    var isLoading: Bool { !loading.isEmpty }

    func cached(_ url: String) -> NSImage? {
        memory.object(forKey: url as NSString)
    }

    func image(for url: String) async -> NSImage? {
        if let image = cached(url) { return image }
        if let task = loading[url] { return await task.value }
        let file = directory.appendingPathComponent(Self.fileName(for: url))
        let task = Task.detached(priority: .utility) { await Self.fetch(url, file: file) }
        loading[url] = task
        let image = await task.value
        loading[url] = nil
        if let image { memory.setObject(image, forKey: url as NSString) }
        return image
    }

    private static func fileName(for url: String) -> String {
        SHA256.hash(data: Data(url.utf8)).map { String(format: "%02x", $0) }.joined()
    }

    private static func fetch(_ url: String, file: URL) async -> NSImage? {
        if let data = try? Data(contentsOf: file), let image = NSImage(data: data) {
            return image
        }
        guard let remote = URL(string: url), remote.scheme == "https",
              let (data, response) = try? await URLSession.shared.data(from: remote),
              (response as? HTTPURLResponse)?.statusCode == 200,
              let image = NSImage(data: data)
        else { return nil }
        try? data.write(to: file, options: .atomic)
        return image
    }
}

/// Fills its frame with a remote picture, or a quiet placeholder while there is none.
struct RemoteImage: View {
    let url: String?
    @Local private var loaded: NSImage?

    var body: some View {
        let image = loaded ?? url.flatMap(ImageLoader.shared.cached)
        ZStack {
            Color.primary.opacity(0.06)
            if let image {
                Image(nsImage: image)
                    .resizable()
                    .aspectRatio(contentMode: .fill)
            }
        }
        .task(id: url) {
            loaded = nil
            guard let url else { return }
            loaded = await ImageLoader.shared.image(for: url)
        }
    }
}
