//go:build !linux && !windows && !darwin

package app

// Native operation restoration is implemented for Windows and POSIX (Linux,
// macOS). Other platforms do not substitute a weaker file protocol.
func acquireOperationStore(string)(heldOperationStore,error){return nil,storageError()}
