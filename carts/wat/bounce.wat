;; A cart written directly in WebAssembly text. Lumen loads .wat files as-is:
;;   lumen carts/wat/bounce.wat
;; Shows the raw ABI: import functions from module "lumen", export
;; `memory`, `init`, `update` and `draw`. RGBA mode, 128x128.
(module
  (import "lumen" "set_mode" (func $set_mode (param i32 i32 i32) (result i32)))
  (import "lumen" "cls"      (func $cls (param i32)))
  (import "lumen" "circfill" (func $circfill (param i32 i32 i32 i32)))
  (import "lumen" "circ"     (func $circ (param i32 i32 i32 i32)))
  (import "lumen" "font"     (func $font (param i32 i32)))
  (import "lumen" "text"     (func $text (param i32 i32 i32 i32 i32) (result i32)))
  (import "lumen" "btn"      (func $btn (param i32) (result i32)))

  (memory (export "memory") 1)
  (data (i32.const 0) "HELLO FROM WAT")   ;; 14 bytes
  (data (i32.const 16) "HOLD Z: FAST")    ;; 12 bytes

  (global $x  (mut i32) (i32.const 40))
  (global $y  (mut i32) (i32.const 70))
  (global $dx (mut i32) (i32.const 1))
  (global $dy (mut i32) (i32.const 1))

  (func (export "init")
    (drop (call $set_mode (i32.const 128) (i32.const 128) (i32.const 1))))

  (func $step
    (global.set $x (i32.add (global.get $x) (global.get $dx)))
    (global.set $y (i32.add (global.get $y) (global.get $dy)))
    (if (i32.or (i32.lt_s (global.get $x) (i32.const 10)) (i32.gt_s (global.get $x) (i32.const 117)))
      (then (global.set $dx (i32.sub (i32.const 0) (global.get $dx)))))
    (if (i32.or (i32.lt_s (global.get $y) (i32.const 30)) (i32.gt_s (global.get $y) (i32.const 117)))
      (then (global.set $dy (i32.sub (i32.const 0) (global.get $dy))))))

  (func (export "update")
    (call $step)
    ;; button 4 = A (Z key): double speed
    (if (call $btn (i32.const 4)) (then (call $step))))

  (func (export "draw")
    (call $cls (i32.const 0x1a1c2cff))
    (call $circfill (global.get $x) (global.get $y) (i32.const 9) (i32.const 0xf08a4bff))
    (call $circ (global.get $x) (global.get $y) (i32.const 12) (i32.const 0xffd16680))
    (call $font (i32.const 0) (i32.const 1))
    (drop (call $text (i32.const 0) (i32.const 14) (i32.const 8) (i32.const 6) (i32.const 0xfff6e0ff)))
    (call $font (i32.const 1) (i32.const 1))
    (drop (call $text (i32.const 16) (i32.const 12) (i32.const 8) (i32.const 18) (i32.const 0x8a8fa8ff)))))
