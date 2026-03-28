// IPC bridge between the Rust host and the JavaScript viewer layer.
// Commands arrive from Rust via window.handleCommand().
// Events are sent back to Rust via sendEvent().

/**
 * Handle a command received from the Rust IPC host.
 * Stub — will be implemented in Session 3.
 * @param {string} commandJson - JSON-encoded ViewerCommand
 */
window.handleCommand = function(commandJson) {
    console.log("Received command:", commandJson);
};

/**
 * Send an event back to the Rust IPC host.
 * Uses wry's postMessage bridge if available, otherwise logs to console.
 * @param {string} eventJson - JSON-encoded ViewerEvent
 */
function sendEvent(eventJson) {
    if (window.ipc && window.ipc.postMessage) {
        window.ipc.postMessage(eventJson);
    } else {
        console.log("No IPC connection, event:", eventJson);
    }
}

console.log("Bridge loaded, awaiting IPC connection");
