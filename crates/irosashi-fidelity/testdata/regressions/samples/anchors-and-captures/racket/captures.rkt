#lang racket
(define (f |x y| z) (+ z 1))
(define (|my fn| a) a)
(let ([|a b| 1]) |a b|)
(struct point (|x pos| y))
(lambda (|arg one|) |arg one|)
