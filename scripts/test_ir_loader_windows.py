import unittest
from windows_release import windows_command

class WindowsLinkerGate(unittest.TestCase):
    def test_x64_relocations(self):
        import struct
        from windows_release import verify_relocations
        data = bytearray(1024)
        struct.pack_into('<I',data,60,128)
        struct.pack_into('<4sHH',data,128,b'PE\0\0',0x8664,1)
        struct.pack_into('<H',data,148,240)
        opt = 152
        struct.pack_into('<H',data,opt,0x20b)
        struct.pack_into('<H',data,opt+70,64)
        struct.pack_into('<I',data,opt+108,16)
        struct.pack_into('<II',data,opt+152,4096,12)
        struct.pack_into('<III',data,opt+240+12,4096,512,512)
        struct.pack_into('<IIHH',data,512,8192,12,0xa008,0)
        self.assertEqual(verify_relocations(data),1)
        struct.pack_into('<H',data,522,0x3010)
        with self.assertRaisesRegex(ValueError, 'relocation type 3'):
            verify_relocations(data)

    def test_windows_linker(self):
        command = windows_command([])
        self.assertIn("rust-lld", command)
        self.assertIn("--stack=16777216", command)

if __name__ == "__main__":
    unittest.main()
