package main

import (
	"bytes"
	"errors"
	"testing"
)

func TestEncodeRemainingLength(t *testing.T) {
	t.Parallel()

	cases := []struct {
		length int
		want   []byte
	}{
		{0, []byte{0x00}},
		{127, []byte{0x7F}},
		{128, []byte{0x80, 0x01}},
		{321, []byte{0xC1, 0x02}},
		{16_383, []byte{0xFF, 0x7F}},
		{16_384, []byte{0x80, 0x80, 0x01}},
		{2_097_151, []byte{0xFF, 0xFF, 0x7F}},
		{2_097_152, []byte{0x80, 0x80, 0x80, 0x01}},
		{268_435_455, []byte{0xFF, 0xFF, 0xFF, 0x7F}},
	}

	for _, tc := range cases {
		got, err := encodeRemainingLength(tc.length)
		if err != nil {
			t.Fatalf("encodeRemainingLength(%d): %v", tc.length, err)
		}

		if !bytes.Equal(got, tc.want) {
			t.Errorf("encodeRemainingLength(%d) = % x, want % x", tc.length, got, tc.want)
		}
	}
}

func TestEncodeRemainingLengthOutOfRange(t *testing.T) {
	t.Parallel()

	for _, length := range []int{-1, 268_435_456} {
		_, err := encodeRemainingLength(length)
		if !errors.Is(err, errRemainingLengthOutOfRange) {
			t.Errorf("encodeRemainingLength(%d): err = %v", length, err)
		}
	}
}

func TestEncodeString(t *testing.T) {
	t.Parallel()

	got, err := encodeString("あ")
	if err != nil {
		t.Fatal(err)
	}

	want := []byte{0x00, 0x03, 0xE3, 0x81, 0x82}
	if !bytes.Equal(got, want) {
		t.Errorf("encodeString(\"あ\") = % x, want % x", got, want)
	}
}
