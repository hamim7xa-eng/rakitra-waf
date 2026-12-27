;; SPDX-License-Identifier: AGPL-3.0-only
;; Example plugin: matches when the request contains the text "rakitra-test-plugin".
;; The interface is described in crates/rakitra-plugin/src/lib.rs.
(module
  (memory (export "memory") 1)
  (data (i32.const 0) "rakitra-test-plugin")

  ;; Each request gets a new instance, so one allocation is enough.
  (func (export "rk_alloc") (param $length i32) (result i32)
    (drop (memory.grow
      (i32.add (i32.shr_u (local.get $length) (i32.const 16)) (i32.const 1))))
    (i32.const 65536))

  (func (export "rk_inspect") (param $address i32) (param $length i32) (result i32)
    (local $at i32) (local $last i32) (local $i i32)
    (local.set $at (local.get $address))
    (local.set $last
      (i32.sub (i32.add (local.get $address) (local.get $length)) (i32.const 19)))
    (block $done
      (loop $next
        (br_if $done (i32.gt_s (local.get $at) (local.get $last)))
        (local.set $i (i32.const 0))
        (block $differs
          (loop $same
            (br_if $differs
              (i32.ne
                (i32.load8_u (i32.add (local.get $at) (local.get $i)))
                (i32.load8_u (local.get $i))))
            (local.set $i (i32.add (local.get $i) (i32.const 1)))
            (br_if $same (i32.lt_u (local.get $i) (i32.const 19))))
          (return (i32.const 1)))
        (local.set $at (i32.add (local.get $at) (i32.const 1)))
        (br $next)))
    (i32.const 0)))
