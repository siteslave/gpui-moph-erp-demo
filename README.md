# nrefer-erp

โปรแกรมส่งข้อมูล HIS เข้าสู่ระบบ MOPH ERP (Ministry of Public Health Enterprise Resource Planning)

## 📋 คำอธิบาย

nrefer-erp เป็นโปรแกรมที่พัฒนาด้วย Rust สำหรับดึงข้อมูลจากฐานข้อมูล HIS (Hospital Information System) และส่งข้อมูลเข้าสู่ระบบ MOPH ERP โดยใช้ GPUI (GPU-accelerated UI framework) สำหรับสร้างส่วนติดต่อผู้ใช้ที่ทันสมัยและรวดเร็ว

## 📸 ภาพตัวอย่าง

### หน้า Export Data
![Export Data Screen](demo/ss1.jpg)
*หน้าจอสำหรับเลือกช่วงวันที่และ Export ข้อมูลจากฐานข้อมูล HIS*

### หน้า Export Results
![Export Results Screen](demo/ss2.jpg)
*แสดงผลลัพธ์การ Export พร้อมสถิติจำนวนข้อมูลแต่ละประเภท*

### หน้า Settings
![Settings Screen](demo/ss3.jpg)
*หน้าตั้งค่าสำหรับกำหนดค่าฐานข้อมูล, API credentials, และเปลี่ยนธีม*

## ✨ คุณสมบัติ

- 🏥 **ดึงข้อมูลจาก HIS Database**
  - ข้อมูลผู้ป่วยในแยกตามแผนก (IPD by Clinic)
  - ข้อมูลผู้ป่วยในแยกตามตึก (IPD by Ward)
  - ข้อมูลผู้ป่วยนอก (OPD)
  - ข้อมูลตึก (Ward)
  - ข้อมูลเตียง (Bed)

- 📤 **ส่งข้อมูลเข้า MOPH ERP API**
  - รองรับการส่งข้อมูลแบบ Real-time
  - ระบบ Authentication ด้วย API Key และ Secret Key
  - อัปเดทสถานะการส่งข้อมูลอัตโนมัติ

- 🔒 **ความปลอดภัย**
  - เข้ารหัสข้อมูลสำคัญ (API Key, Secret Key, Database Password) ด้วย AES-256-GCM
  - รองรับการเชื่อมต่อ MySQL ผ่าน SSL/TLS
  - จัดการ Token อย่างปลอดภัย

- 🎨 **ส่วนติดต่อผู้ใช้**
  - UI ที่ทันสมัยและใช้งานง่าย
  - รองรับภาษาไทย (Thai locale)
  - รองรับ 21 ธีมสี (Light/Dark themes)
  - ฟอนต์ Kanit สำหรับการแสดงผลภาษาไทย

- 📊 **การจัดการข้อมูล**
  - เลือกช่วงวันที่สำหรับการ Export
  - ดูผลลัพธ์การ Export ก่อนส่ง
  - แสดงสถิติจำนวนข้อมูลแต่ละประเภท

## 🚀 การติดตั้งและใช้งาน

### ความต้องการของระบบ

- Windows 10/11
- Rust toolchain (stable)
- Windows SDK (สำหรับ DirectX shader compiler)
- MySQL Database (HIS)
- เชื่อมต่ออินเทอร์เน็ต (สำหรับส่งข้อมูลเข้า MOPH ERP API)

### การติดตั้ง

1. **Clone repository:**
   ```bash
   git clone <repository-url>
   cd nrefer-erp
   ```

2. **ติดตั้ง Rust:**
   - ดาวน์โหลดและติดตั้งจาก [rustup.rs](https://rustup.rs/)

3. **ตรวจสอบ Windows SDK:**
   ```powershell
   Get-ChildItem -Path "C:\Program Files (x86)\Windows Kits" -Recurse -Filter "fxc.exe" -ErrorAction SilentlyContinue | Select-Object -First 1 -ExpandProperty FullName
   ```

4. **สร้างไฟล์ config:**
   ```bash
   copy config.example.yaml config.yaml
   ```

5. **แก้ไข config.yaml:**
   - กำหนดค่าการเชื่อมต่อฐานข้อมูล
   - กำหนดค่า API credentials (ใช้การเข้ารหัส - ดูวิธีการด้านล่าง)

### การ Build

**Development Build:**
```bash
build.bat
# หรือ
cargo build
```

**Release Build:**
```bash
build.bat release
# หรือ
cargo build --release
```

### การรันโปรแกรม

**Development Mode:**
```bash
run.bat
# หรือ
cargo run
```

**Release Mode:**
```bash
target\release\nrefer-erp.exe
```

## ⚙️ การตั้งค่า

### 1. การเข้ารหัสข้อมูลสำคัญ

โปรแกรมใช้ AES-256-GCM สำหรับเข้ารหัสข้อมูลสำคัญ:

1. เปิดโปรแกรมและไปที่หน้า **Settings**
2. กรอกข้อมูลในช่อง:
   - Database Password
   - API Key
   - Secret Key
3. กดปุ่ม **บันทึก**
4. ข้อมูลจะถูกเข้ารหัสและบันทึกใน `config.yaml`

หากต้องการเปลี่ยน AES key ให้แก้ไขไฟล์ `src\crypto.rs` โดยค้นหาคำว่า `NREFER_MASTER_PASSWORD` แล้วเปลี่ยน default key ตามต้องการ

### 2. การตั้งค่าฐานข้อมูล

```yaml
database:
  host: 127.0.0.1
  port: 3306
  database: hosxp_db
  user: hosxp_user
  password_encrypted: <encrypted-password>
  ssl: false
```

### 3. การตั้งค่า API

```yaml
api:
  endpoint: https://referlink.moph.go.th/api
  api_key_encrypted: <encrypted-api-key>
  secret_key_encrypted: <encrypted-secret-key>
  hospcode: "11054"
  his_provider: hosxpv3
  hospcode_9_digits: "110540000"
```

## 📖 วิธีใช้งาน

### 1. การ Export ข้อมูล

1. เปิดโปรแกรมและไปที่หน้า **Export Data**
2. เลือกวันที่
3. กดปุ่ม **Export** เพื่อดึงข้อมูลจากฐานข้อมูล
4. รอจนกว่าการ Export เสร็จสิ้น
5. ระบบจะแสดงผลลัพธ์ในหน้า **Export Results**

### 2. การส่งข้อมูลเข้า MOPH ERP

1. หลังจาก Export ข้อมูลเสร็จแล้ว
2. ตรวจสอบข้อมูลในหน้า **Export Results**
3. กดปุ่ม **ส่งเข้า MOPH ERP**
4. รอจนกว่าการส่งข้อมูลเสร็จสิ้น (5-30 วินาที)
5. ระบบจะแสดงผลลัพธ์การส่งข้อมูล

### 3. การเปลี่ยนธีม

แก้ไขไฟล์ `main.rs` ประมาณบรรทัดที่ `1454`

## 🎨 ธีมที่รองรับ

โปรแกรมรองรับ 21 ธีมที่หลากหลาย:

**Light Themes:**
- Default Light
- Ayu Light
- Catppuccin Latte
- Everforest Light
- Gruvbox Light
- Solarized Light
- และอื่นๆ

**Dark Themes:**
- Default Dark
- Adventure
- Alduin
- Gruvbox Dark
- Tokyo Night / Storm / Moon
- Catppuccin (Frappé, Macchiato, Mocha)
- และอื่นๆ

## 📁 โครงสร้างโปรเจค

```
nrefer-erp/
├── src/
│   ├── main.rs                    # Entry point และ UI หลัก
│   ├── config.rs                  # Configuration management
│   ├── crypto.rs                  # Encryption/Decryption
│   ├── export_data.rs             # Database queries และ Export logic
│   ├── export_results_dialog.rs   # Export results display
│   ├── settings.rs                # Settings page
│   └── sidebar.rs                 # Sidebar navigation
├── themes/                        # JSON theme files (21 themes)
├── gpui-component-fork/           # GPUI component library (with Thai locale)
├── config.yaml                    # Configuration file (encrypted credentials)
├── config.example.yaml            # Example configuration
├── Cargo.toml                     # Rust dependencies
├── build.bat                      # Build script for Windows
├── run.bat                        # Run script for Windows
├── BUILD.md                       # Detailed build instructions
├── MOPH_API.md                    # API documentation
└── README.md                      # This file
```

## 🔧 Technologies Used

- **Rust** - ภาษาโปรแกรมหลัก
- **GPUI** - GPU-accelerated UI framework
- **SQLx** - MySQL database connectivity
- **Reqwest** - HTTP client for API calls
- **Tokio** - Async runtime
- **AES-GCM** - Encryption (AES-256-GCM)
- **Serde** - Serialization/Deserialization
- **Chrono** - Date and time handling

## 📚 เอกสารเพิ่มเติม

- [BUILD.md](BUILD.md) - คำแนะนำการ Build โดยละเอียด
- [MOPH_API.md](MOPH_API.md) - เอกสาร API Integration

## 🐛 การแก้ไขปัญหา

### ปัญหา: "Failed to find fxc.exe"

**วิธีแก้:**
1. ใช้ `build.bat` หรือ `build.ps1` แทนการ build ตรงๆ
2. หรือเพิ่ม Windows SDK bin directory เข้า PATH

### ปัญหา: "การเข้าสู่ระบบล้มเหลว"

**วิธีแก้:**
1. ตรวจสอบ API endpoint ใน Settings
2. ตรวจสอบ API Key และ Secret Key
3. ตรวจสอบ hospcode ว่าถูกต้อง
4. ตรวจสอบการเชื่อมต่ออินเทอร์เน็ต

### ปัญหา: "เชื่อมต่อฐานข้อมูลไม่ได้"

**วิธีแก้:**
1. ตรวจสอบ host, port, database name ใน Settings
2. ตรวจสอบ username และ password
3. ตรวจสอบว่า MySQL Server กำลังทำงาน
4. ตรวจสอบ firewall settings

### ปัญหา: "ฟอนต์ไทยแสดงผลไม่ถูกต้อง"

**วิธีแก้:**
1. ตรวจสอบว่าฟอนต์ Kanit ถูกติดตั้งในระบบ
2. ทุกธีมได้ถูกตั้งค่าให้ใช้ฟอนต์ Kanit แล้ว
3. ลองเปลี่ยนธีมและเปิดโปรแกรมใหม่

## 🔐 ความปลอดภัย

- **Encryption:** ข้อมูลสำคัญถูกเข้ารหัสด้วย AES-256-GCM
- **Key Derivation:** ใช้ PBKDF2 สำหรับ key derivation
- **Secure Storage:** API keys และ passwords ไม่ถูกเก็บในรูปแบบ plaintext
- **HTTPS:** การสื่อสารกับ MOPH API ใช้ HTTPS (TLS/SSL)
- **Token Management:** Token มีอายุจำกัด (12 ชั่วโมง) และไม่ถูกเก็บถาวร

## 📝 หมายเหตุ

- **ช่วงวันที่:** สามารถ Export ได้สูงสุด 31 วันต่อครั้ง
- **Performance:** การส่งข้อมูลใช้เวลา 5-30 วินาที ขึ้นอยู่กับปริมาณข้อมูล
- **UI Blocking:** ระหว่างการส่งข้อมูล UI จะหยุดชั่วคราว (blocking mode)
- **Internet Required:** ต้องมีการเชื่อมต่ออินเทอร์เน็ตสำหรับการส่งข้อมูล

## 📄 License

This project is proprietary software for use with MOPH ERP system.

## 👥 Support

สำหรับคำถามหรือปัญหาในการใช้งาน:
- ตรวจสอบเอกสารใน BUILD.md และ MOPH_API.md
- ตรวจสอบ console logs สำหรับข้อความ error โดยละเอียด
---

**Version:** 0.1.0  
**Updated:** January 2025
