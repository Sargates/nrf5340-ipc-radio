#![no_std]
use core::panic; 

/// Perform a wrapping write on a buffer `dst` with an offset `idx`, copying
/// the contents from `src`. The index `idx` is an offset within `dst`, not the
/// `src` buffer.
///
/// Returns:
/// - The new write index (the index following the last byte in the sequence)
///
/// Panics:
/// - `src.len()` > `dst.len()`. The implementation assumes `src` fits into
/// `dst`
/// - `idx` > `dst.len()`. Cannot write outside bounds of `dst`
pub fn write_with_wrap(dst: &mut [u8], idx: usize, src: &[u8]) -> usize {
    let dst_len = dst.len();
    let src_len = src.len();

    // cases:
    // if dst is bigger than src, copy the contents of the buffer and return the new write head
    // if idx > dst_len, error--outside of memory bounds
    // if src is bigger than dst, error--can't write entire dst buffer

    // we love safety by runtime panic!
    if src_len > dst_len { panic!("Tried a wrapping write on a destination that is smaller than src") }
    if idx > dst_len { panic!("Tried a wrapping write to a starting index that is outside range of destination") }

    let at_most_left = dst_len-idx; // can write "at most" this many
    if at_most_left >= src_len {
        dst[idx..idx+src_len].copy_from_slice(src);
        idx+src_len
    } else {
        dst[idx..].copy_from_slice(&src[0..at_most_left]);
        let left = src_len-at_most_left;
        dst[..left].copy_from_slice(&src[src_len-left..]);
        left
    }
}

/// Perform a wrapping read on a buffer `src` with an offset `idx` and copy the
/// contents into `dst`. The index `idx` is an offset within `src`, not the
/// `dst` buffer.
///
/// Returns:
/// - The new read index (the index following the last byte in the sequence)
///
/// Panics:
/// - `src.len()` < `dst.len()`. The implementation assumes `dst` will be
/// fully populated
/// - `idx` > `src.len()`. Cannot read outside bounds of `src`
pub fn read_with_wrap(src: &[u8], idx: usize, dst: &mut [u8]) -> usize {
    let src_len = src.len();
    let dst_len = dst.len();

    // cases:
    // if dst is bigger than src, copy the contents of the buffer and return the new read head
    // if idx > dst_len, error--outside of memory bounds
    // if src is bigger than dst, error--can't write entire dst buffer

    // we love safety by runtime panic!
    if dst_len > src_len { panic!("Tried a wrapping read on a src that is smaller than dst") }
    if idx > dst_len { panic!("Tried a wrapping read at a starting index that is outside range of source") }

    // $idx + dst_len <= src_len$
    // define $at_most_left = src_len-idx$ and rewrite
    // $dst_len <= at_most_left$
    let at_most_left = src_len-idx; // can read "at most" this many
    if at_most_left >= dst_len {
        dst.copy_from_slice(&src[idx..idx+dst_len]);
        idx+dst_len
    } else {
        dst[..at_most_left].copy_from_slice(&src[idx..]);
        let left = dst_len-at_most_left;
        dst[at_most_left..].copy_from_slice(&src[..left]);
        left
    }
}

//* passes all of these tests when I ran it on my desktop
// #[cfg(test)]
// mod tests {
//     use super::*;
//     #[test]
//     fn write_no_overflow() {
//         let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let src = [0, 1, 2, 3, 4, 5, 6];
//         write_circular(&mut dst, 7usize, &src);
//         assert_eq!(dst, [0, 1, 2, 3, 4, 5, 6, 0, 1, 2, 3, 4, 5, 6, 14, 15])
//     }
//     #[test]
//     fn write_offset() {
//         let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let src = [6, 5, 4, 3, 2, 1, 0];
//         write_circular(&mut dst[2..], 0usize, &src);
//         assert_eq!(dst, [0, 1, 6, 5, 4, 3, 2, 1, 0, 9, 10, 11, 12, 13, 14, 15])
//     }
//     #[test]
//     fn write_offset_overflow() {
//         let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let src = [10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
//         write_circular(&mut dst[3..], 9usize, &src);
//         assert_eq!(dst, [0, 1, 2, 6, 5, 4, 3, 2, 1, 0, 10, 11, 10, 9, 8, 7])
//     }
//     #[test]
//     fn write_equal_length_idx0() {
//         let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let src = [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
//         write_circular(&mut dst, 0usize, &src);
//         assert_eq!(dst, [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0])
//     }
//     #[test]
//     fn write_equal_length_nonzero_idx() {
//         let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let src = [15, 14, 13, 12, 11, 10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
//         write_circular(&mut dst, 11usize, &src);
//         assert_eq!(dst, [10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0, 15, 14, 13, 12, 11])
//     }
//     #[test]
//     fn write_equal_length_offset_idx0() {
//         let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let src = [6, 5, 4, 3, 2, 1, 0];
//         write_circular(&mut dst[9..], 0usize, &src);
//         assert_eq!(dst, [0, 1, 2, 3, 4, 5, 6, 7, 8, 6, 5, 4, 3, 2, 1, 0])
//     }
//     #[test]
//     fn write_equal_length_offset_nonzero_idx() {
//         let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let src = [10, 9, 8, 7, 6, 5, 4, 3, 2, 1, 0];
//         write_circular(&mut dst[5..], 7usize, &src);
//         assert_eq!(dst, [0, 1, 2, 3, 4, 6, 5, 4, 3, 2, 1, 0, 10, 9, 8, 7])
//     }
//     #[test]
//     #[should_panic]
//     fn write_src_bigger_than_dst() {
//         let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let src = [32;32];
//         write_circular(&mut dst[8..], 7usize, &src);
//     }
//     #[test]
//     #[should_panic]
//     fn write_idx_outside_dst() {
//         let mut dst = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let src = [11; 10];
//         write_circular(&mut dst[8..], 17usize, &src);
//     }
//
//     #[test]
//     fn read_no_overflow() {
//         let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let mut dst = [32;7];
//         read_circular(&src, 7usize, &mut dst);
//         assert_eq!(dst, [7, 8, 9, 10, 11, 12, 13])
//     }
//     #[test]
//     fn read_offset() {
//         let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let mut dst = [32; 7];
//         read_circular(&src[2..], 0usize, &mut dst);
//         assert_eq!(dst, [2, 3, 4, 5, 6, 7, 8])
//     }
//     #[test]
//     fn read_offset_overflow() {
//         let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let mut dst = [32; 9];
//         read_circular(&src[3..], 9usize, &mut dst);
//         assert_eq!(dst, [12, 13, 14, 15, 3, 4, 5, 6, 7])
//     }
//     #[test]
//     fn read_equal_length_idx0() {
//         let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let mut dst = [32; 16];
//         read_circular(&src, 0usize, &mut dst);
//         assert_eq!(dst, [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15])
//     }
//     #[test]
//     fn read_equal_length_nonzero_idx() {
//         let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let mut dst = [32; 16];
//         read_circular(&src, 11usize, &mut dst);
//         assert_eq!(dst, [11, 12, 13, 14, 15, 0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
//     }
//     #[test]
//     fn read_equal_length_offset_idx0() {
//         let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let mut dst = [32; 7];
//         read_circular(&src[9..], 0usize, &mut dst);
//         assert_eq!(dst, [9, 10, 11, 12, 13, 14, 15])
//     }
//     #[test]
//     fn read_equal_length_offset_nonzero_idx() {
//         let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let mut dst = [32; 11];
//         read_circular(&src[5..], 7usize, &mut dst);
//         assert_eq!(dst, [12, 13, 14, 15, 5, 6, 7, 8, 9, 10, 11])
//     }
//     #[test]
//     #[should_panic]
//     fn write_dst_bigger_than_src() {
//         let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let mut dst = [32; 32];
//         read_circular(&src[8..], 7usize, &mut dst);
//     }
//     #[test]
//     #[should_panic]
//     fn read_idx_outside_src() {
//         let src = [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15];
//         let mut dst = [11; 10];
//         read_circular(&src[8..], 32usize, &mut dst);
//     }
// }
