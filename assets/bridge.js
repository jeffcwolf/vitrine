// IPC bridge between the Rust host and the JavaScript viewer layer.
//
// Commands arrive from Rust via handleCommand() (called by wry's evaluate_script).
// Events are sent back to Rust via sendEvent() → window.ipc.postMessage().
//
// Contract:
// - handleCommand() MUST NOT throw. Errors are caught and sent back as Error events.
// - sendEvent() sends a JSON object with a "type" field matching a ViewerEvent variant.
// - On page load, a Ready event is sent to signal the Rust host.

/**
 * Send an event back to the Rust IPC host.
 * @param {Object} event - An object with a "type" field matching a ViewerEvent variant.
 */
function sendEvent(event) {
    try {
        if (window.ipc && window.ipc.postMessage) {
            window.ipc.postMessage(JSON.stringify(event));
        } else {
            console.log("No IPC connection, event:", JSON.stringify(event));
        }
    } catch (e) {
        console.error("sendEvent failed:", e);
    }
}

/**
 * Handle a command received from the Rust IPC host.
 * Called by wry's evaluate_script with a parsed JSON object.
 * Dispatches based on the "type" field.
 *
 * @param {Object} commandJson - Parsed ViewerCommand object with a "type" field.
 */
function handleCommand(commandJson) {
    try {
        var type = commandJson.type;
        var statusEl = document.getElementById("status");

        switch (type) {
            case "LoadImage":
                var source = commandJson.source;
                var sourceDesc = source ? (source.type || "unknown") : "unknown";
                console.log("LoadImage command received, source type:", sourceDesc);
                if (statusEl) {
                    statusEl.textContent = "Image: " + sourceDesc;
                }
                loadImage(commandJson);
                break;

            default:
                console.log("Command received:", type);
                if (statusEl) {
                    statusEl.textContent = "Command: " + type;
                }
                break;
        }
    } catch (e) {
        console.error("handleCommand error:", e);
        sendEvent({ type: "Error", message: "handleCommand failed: " + e.message });
    }
}

/**
 * Load an image into the viewer. Stub — creates the OpenSeadragon viewer
 * if it does not exist, then opens the image source.
 *
 * @param {Object} command - The full LoadImage command object.
 */
function loadImage(command) {
    var source = command.source;
    if (!source) {
        sendEvent({ type: "Error", message: "LoadImage command missing source" });
        return;
    }

    // Ensure the OSD viewer exists (deferred creation — see viewer.html).
    if (!window.vitrineViewer) {
        window.vitrineViewer = OpenSeadragon({
            id: "viewer",
            prefixUrl: "/assets/openseadragon/images/",
            showNavigationControl: true,
            crossOriginPolicy: "Anonymous"
        });
    }

    var viewer = window.vitrineViewer;

    switch (source.type) {
        case "Iiif":
            viewer.open(source.info_json_url);
            console.log("Opening IIIF source:", source.info_json_url);
            break;

        case "LocalDirect":
            viewer.open({
                type: "image",
                url: "/raw/" + encodeURIComponent(source.file_path.split("/").pop().split("\\").pop())
            });
            console.log("Opening local direct image:", source.file_path);
            break;

        case "LocalTiled":
            console.log("LocalTiled not yet implemented, source:", source.file_path);
            sendEvent({ type: "Error", message: "LocalTiled not yet implemented" });
            break;

        default:
            console.log("Unknown image source type:", source.type);
            sendEvent({ type: "Error", message: "Unknown image source type: " + source.type });
            break;
    }
}

// Expose handleCommand globally for wry's evaluate_script.
window.handleCommand = handleCommand;

// Send Ready event on page load.
if (document.readyState === "complete" || document.readyState === "interactive") {
    sendEvent({ type: "Ready" });
} else {
    document.addEventListener("DOMContentLoaded", function () {
        sendEvent({ type: "Ready" });
    });
}

console.log("Bridge loaded, IPC ready");
