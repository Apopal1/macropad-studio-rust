/// Only unwind unmatched downs in the prefix accepted by SendInput.
/// Preserve Unicode scan values and extended-key flags.
pub(super) fn release_prefix(
    sequence: &[(u16, u16, u32)],
    sent: usize,
    up: u32,
) -> Vec<(u16, u16, u32)> {
    let mut held = Vec::new();
    for &(key, scan, flags) in sequence.iter().take(sent) {
        let release = (key, scan, flags | up);
        if flags & up == 0 {
            held.push(release);
        } else if let Some(i) = held.iter().rposition(|item| *item == release) {
            held.remove(i);
        }
    }
    held.reverse();
    held
}
#[test]
fn unwind_only_outstanding_inputs_in_reverse() {
    let seq = [
        (17, 0, 0),
        (37, 0, 1),
        (37, 0, 3),
        (17, 0, 2),
        (0, 9786, 4),
        (0, 9786, 6),
    ];
    for n in [0, 4, 6] {
        assert!(release_prefix(&seq, n, 2).is_empty());
    }
    assert_eq!(release_prefix(&seq, 2, 2), [(37, 0, 3), (17, 0, 2)]);
    assert_eq!(release_prefix(&seq, 3, 2), [(17, 0, 2)]);
    assert_eq!(release_prefix(&seq, 5, 2), [(0, 9786, 6)]);
}
