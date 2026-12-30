# Sources

This code was written for QuarkFold and has the license of QuarkFold. The format is that of RFC 1951.

It uses ideas of these projects:

- [libdeflate](https://github.com/ebiggers/libdeflate) (MIT): match finders with 16-bit positions and a moving base, the two latest positions for three bytes, the least match length for data with few different bytes, the layout of decoder tables with a second level. Its notice is below.
- [Zopfli](https://github.com/google/zopfli) (Apache-2.0): equal lengths for neighbors in the header of a block, and repeated choices with the costs of the last one. No code was taken.

7-Zip was only used as a program to compare with.

## libdeflate

Copyright 2016 Eric Biggers
Copyright 2024 Google LLC

Permission is hereby granted, free of charge, to any person
obtaining a copy of this software and associated documentation files
(the "Software"), to deal in the Software without restriction,
including without limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of the Software,
and to permit persons to whom the Software is furnished to do so,
subject to the following conditions:

The above copyright notice and this permission notice shall be
included in all copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND,
EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF
MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS
BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN
ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN
CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
