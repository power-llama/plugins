package main

import "unsafe"

// The most frames that the program gives at once.
const block = 256

var (
	channels int32
	// 1 changes nothing.
	level float32 = 1
	// Where the program writes the sound, and reads it again. It never moves.
	samples []float32
)

// Prepares the memory and the variables of Go. Power Llama does not call it: the first function that it calls
// must do it, before anything else.
//
//go:linkname initialize _initialize
func initialize()

// effect: its place in effects.json, which only has one.
//
//export power_start
func start(effect, rate, count int32) unsafe.Pointer {
	initialize()
	channels = count
	samples = make([]float32, block*count)
	return unsafe.Pointer(&samples[0])
}

// parameter: its place in the parameters of effects.json.
//
//export power_set
func set(parameter int32, value float32) {
	if parameter == 0 {
		level = value / 100
	}
}

//export power_process
func process(frames int32) {
	sound := samples[:frames*channels]
	for i := range sound {
		sound[i] *= level
	}
}

// An effect that remembers the sound, such as an echo, forgets it here.
//
//export power_reset
func reset() {}

// Never called, but Go wants one.
func main() {}
