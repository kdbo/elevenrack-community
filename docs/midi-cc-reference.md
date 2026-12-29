# MIDI CC Reference scroll fix

On the Eleven Rack, open **User Options → MIDI CC Reference**. On affected firmware, turning Scroll past **RIG INPUT SELECT** could leave the front panel unresponsive until restart. The external editor could still respond.

There are 75 populated pages. The old scroll handler allowed a 76th selection, where the display expected a page but found an empty entry. Emulation confirmed the invalid read. It did not establish the exact sequence leading to the physical freeze.

Custom firmware **2.0.2 b155** introduced two checks retained in **b190**. The scroll control stops at page 75, and the display redirects an out-of-range page request to the last valid page. The fix leaves MIDI assignments and CC values unchanged. No editor change is required.

To check the fix, scroll from **BANK SEL/KNOBS** to **RIG INPUT SELECT**. Keep turning slowly and then quickly. The last page should stay visible. Scroll back one page, exit and reopen the reference.
