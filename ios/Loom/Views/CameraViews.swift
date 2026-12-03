import AVFoundation
import AVKit
import Photos
import SwiftUI
import UIKit
import UniformTypeIdentifiers

/// What the camera took, for its review sheet: a photo's bytes and its picture, or a
/// video's file.
struct Taken: Identifiable {
    enum Kind {
        case photo(Data, UIImage)
        case video(URL)
    }

    let id = UUID()
    var kind: Kind

    var isVideo: Bool {
        if case .video = kind { true } else { false }
    }
}

/// The + sheet's Camera (LOO-584): iOS's own camera, for a photo or a video, as
/// `UIImagePickerController` gives it, with its Retake and Use Photo.
struct CameraPicker: UIViewControllerRepresentable {
    /// Photos alone, as a view's file field takes them.
    var photosOnly = false
    var took: (Taken) -> Void
    var cancel: () -> Void

    func makeUIViewController(context: Context) -> UIImagePickerController {
        let c = UIImagePickerController()
        c.sourceType = .camera
        c.mediaTypes = photosOnly ? [UTType.image.identifier] : [UTType.image.identifier, UTType.movie.identifier]
        c.videoQuality = .typeHigh
        // Long enough for a clip to show an agent, short enough to go up (64 MB).
        c.videoMaximumDuration = Camera.longestVideo
        c.delegate = context.coordinator
        return c
    }

    func updateUIViewController(_ c: UIImagePickerController, context: Context) {}

    func makeCoordinator() -> Coordinator { Coordinator(self) }

    @MainActor final class Coordinator: NSObject, UIImagePickerControllerDelegate, UINavigationControllerDelegate {
        let parent: CameraPicker
        init(_ parent: CameraPicker) { self.parent = parent }

        func imagePickerController(_ picker: UIImagePickerController, didFinishPickingMediaWithInfo info: [UIImagePickerController.InfoKey: Any]) {
            if let url = info[.mediaURL] as? URL {
                parent.took(Taken(kind: .video(url)))
            } else if let image = info[.originalImage] as? UIImage, let data = image.jpegData(compressionQuality: 1) {
                parent.took(Taken(kind: .photo(data, image)))
            } else {
                parent.cancel()
            }
        }

        func imagePickerControllerDidCancel(_ picker: UIImagePickerController) { parent.cancel() }
    }
}

/// What was taken, before it's attached: the picture or the video, Retake and Attach,
/// and Save to Photos, which the phone keeps as the person left it, off at first, so
/// what's taken for loom stays out of the camera roll unless they want it there.
struct CameraReview: View {
    var taken: Taken
    var retake: () -> Void
    var attach: (_ save: Bool) -> Void
    @AppStorage(Prefs.saveTaken) private var save = false
    @State private var photosOff = false
    @State private var player: AVPlayer?

    var body: some View {
        NavigationStack {
            // Save to Photos right under it, scrolled to when a tall picture leaves no room.
            ScrollView {
                VStack(spacing: Tokens.Space.l) {
                    Group {
                        switch taken.kind {
                        case .photo(_, let image):
                            Image(uiImage: image)
                                .resizable()
                                .scaledToFit()
                        case .video:
                            VideoPlayer(player: player)
                                .frame(height: 480)
                        }
                    }
                    .clipShape(RoundedRectangle(cornerRadius: Tokens.Radius.card + 6, style: .continuous))
                    .frame(maxWidth: .infinity)
                    .accessibilityLabel(taken.isVideo ? "The video taken" : "The photo taken")
                    Toggle("Save to Photos", isOn: $save)
                        .font(Fonts.ui(Tokens.PhoneSize.body))
                        .padding(.horizontal, Tokens.Space.l)
                        .frame(minHeight: 52)
                        .background(Color(uiColor: .tertiarySystemFill), in: RoundedRectangle(cornerRadius: 22, style: .continuous))
                        .accessibilityIdentifier("saveToPhotos")
                }
                .padding(.horizontal, Tokens.Space.l)
                .padding(.bottom, Tokens.Space.l)
            }
            .navigationTitle(taken.isVideo ? "Video" : "Photo")
            .navigationBarTitleDisplayMode(.inline)
            .toolbar {
                ToolbarItem(placement: .cancellationAction) {
                    Button("Retake", action: retake)
                }
                ToolbarItem(placement: .confirmationAction) {
                    Button("Attach") { attach(save) }
                        .buttonStyle(.borderedProminent)
                        .tint(P.button)
                        .foregroundStyle(P.buttonInk)
                        .accessibilityIdentifier("attachTaken")
                }
            }
        }
        .presentationDetents([.large])
        .presentationDragIndicator(.visible)
        .onChange(of: save) { _, on in
            // Photos is asked only once saving is turned on.
            if on { Task { if await !Camera.mayAddPhotos() { save = false; photosOff = true } } }
        }
        .alert("Saving to Photos is off for loom", isPresented: $photosOff) {
            Button("Open Settings") { Camera.openSettings() }
            Button("Cancel", role: .cancel) {}
        }
        .onAppear {
            if case .video(let url) = taken.kind { player = AVPlayer(url: url) }
        }
    }
}

/// The camera's permissions, and keeping what it took.
enum Camera {
    static let longestVideo: TimeInterval = 120

    enum Access { case allowed, refused, none }

    /// Whether loom may use the camera, asking the first time.
    @MainActor static func access() async -> Access {
        guard UIImagePickerController.isSourceTypeAvailable(.camera) else { return .none }
        switch AVCaptureDevice.authorizationStatus(for: .video) {
        case .authorized: return .allowed
        case .notDetermined: return await AVCaptureDevice.requestAccess(for: .video) ? .allowed : .refused
        default: return .refused
        }
    }

    /// Whether loom may add to the person's Photos, asking the first time.
    static func mayAddPhotos() async -> Bool {
        switch PHPhotoLibrary.authorizationStatus(for: .addOnly) {
        case .authorized, .limited: return true
        case .notDetermined:
            let s = await PHPhotoLibrary.requestAuthorization(for: .addOnly)
            return s == .authorized || s == .limited
        default: return false
        }
    }

    @MainActor static func openSettings() {
        if let url = URL(string: UIApplication.openSettingsURLString) { UIApplication.shared.open(url) }
    }

    /// Saves what was taken to the person's Photos. Whether it did.
    static func save(_ taken: Taken) async -> Bool {
        guard await mayAddPhotos() else { return false }
        var photo: Data?, video: URL?
        switch taken.kind {
        case .photo(let data, _): photo = data
        case .video(let url): video = url
        }
        let (p, v) = (photo, video)
        return await withCheckedContinuation { done in
            PHPhotoLibrary.shared().performChanges {
                let request = PHAssetCreationRequest.forAsset()
                if let p { request.addResource(with: .photo, data: p, options: nil) }
                if let v { request.addResource(with: .video, fileURL: v, options: nil) }
            } completionHandler: { ok, _ in done.resume(returning: ok) }
        }
    }

    /// A video made smaller to go up, as HEVC at most 1080p, at `to`. The camera's own
    /// file when that can't be done.
    static func smaller(_ url: URL, to out: URL) async -> URL {
        let asset = AVURLAsset(url: url)
        guard let export = AVAssetExportSession(asset: asset, presetName: AVAssetExportPresetHEVC1920x1080) else { return url }
        do {
            try await export.export(to: out, as: .mov)
            return out
        } catch {
            return url
        }
    }
}
