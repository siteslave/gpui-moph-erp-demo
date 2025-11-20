# MOPH ERP API Integration Documentation

## Overview

This document describes the integration with MOPH ERP (Ministry of Public Health Enterprise Resource Planning) API for sending healthcare data from HIS (Hospital Information System).

## API Endpoints

Base URL: `https://x.moph.go.th/api`

### 1. Authentication (Login)

**Endpoint:** `POST /login/api-key`

**Purpose:** Obtain an authentication token for subsequent API calls.

**Request Headers:**
- `Content-Type: application/json`

**Request Body:**
```json
{
  "ip": "127.0.0.1",
  "apiKey": "your-api-key",
  "secretKey": "your-secret-key",
  "hospcode": "11054",
  "sourceApiName": "HIS-connect",
  "apiVersion": "",
  "hisProvider": "hosxpv3"
}
```

**Response:**
```json
{
  "statusCode": 200,
  "token": "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9...",
  "create": "2025-01-20 10:00:00",
  "expire": "2025-01-20 22:00:00"
}
```

### 2. Send Data Endpoints

All data endpoints use the Bearer token from login and follow the same request structure.

**Common Request Headers:**
- `Authorization: Bearer <token>`
- `Content-Type: application/json`

**Common Request Body:**
```json
{
  "ip": "127.0.0.1",
  "hospcode": "11054",
  "hisProvider": "hosxpv3",
  "data": [
    // Array of data objects
  ]
}
```

#### 2.1 IPD by Clinic (ข้อมูลผู้ป่วยในแยกตามแผนก)

**Endpoint:** `POST /nrefer/save-occupancy-rate-by-clinic`

**Data Structure:**
```json
{
  "hospcode": "11054",
  "his": "hosxpv3",
  "clinic": "01",
  "clinic_name": "Internal Medicine",
  "ipd_n": 50,
  "ipd_now": 45
}
```

#### 2.2 IPD by Ward (ข้อมูลผู้ป่วยในแยกตามตึก)

**Endpoint:** `POST /nrefer/save-occupancy-rate-by-ward`

**Data Structure:**
```json
{
  "hospcode": "11054",
  "his": "hosxpv3",
  "wardcode": "W01",
  "wardname": "Medical Ward",
  "ipd_n": 30,
  "ipd_now": 28
}
```

#### 2.3 OPD (ข้อมูลผู้ป่วยนอก)

**Endpoint:** `POST /nrefer/save-sum-opd-visit-by-clinic`

**Data Structure:**
```json
{
  "hospcode": "11054",
  "his": "hosxpv3",
  "clinic": "01",
  "clinic_name": "Internal Medicine",
  "n": 150
}
```

#### 2.4 Ward (ข้อมูลตึก)

**Endpoint:** `POST /nrefer/save-ward`

**Data Structure:**
```json
{
  "hospcode": "11054",
  "wardcode": "W01",
  "wardname": "Medical Ward",
  "bedcount_all": 50
}
```

#### 2.5 Bed (ข้อมูลเตียง)

**Endpoint:** `POST /nrefer/save-bed-no`

**Data Structure:**
```json
{
  "hospcode": "11054",
  "hcode5": "11054",
  "hcode9": "110540000",
  "bedno": "B001",
  "bedtype": "1",
  "bedtype_name": "ปกติ",
  "roomno": "R101",
  "wardcode": "W01",
  "wardname": "Medical Ward",
  "std_code": "STD001",
  "bed_status_type_id": 1,
  "bed_status_type_name": "ว่าง",
  "isactive": 1,
  "bedtype_hos": "G"
}
```

### 3. Update Status (อัปเดทสถานะการส่งข้อมูล)

**Endpoint:** `POST /moph-erp/his-connect/update`

**Purpose:** Update the status after all data has been sent successfully.

**Request Headers:**
- `Authorization: Bearer <token>`
- `source-agent: HISConnect-<version>-<hospcode>-<timestamp>`
- `user-agent: nrefer-erp`
- `Content-Type: application/json`

**Request Body:**
```json
{
  "data": {
    "api_date": "2025-01-20 12:21:00",
    "server_date": "2025-01-20 12:21:00",
    "hospcode": "11054",
    "his": "hosxpv3",
    "version": "0.1.0",
    "apiKey": "your-api-key"
  }
}
```

**Response:**
```json
{
  "statusCode": 200,
  "message": "Status updated successfully"
}
```

## Implementation Flow

```
1. User clicks "ส่งเข้า MOPH ERP" button
   ↓
2. Load configuration (endpoint, api_key, secret_key, hospcode, his_provider)
   ↓
3. Validate configuration
   ↓
4. Call moph_login() to get authentication token
   ↓
5. For each dataset (ipt_by_clinic, ipd_by_ward, opd, ward, bed):
   - Call moph_send_data() with appropriate endpoint
   - Track success/failure
   ↓
6. After all datasets are sent:
   - Call moph_update_status() to notify completion
   ↓
7. Show result dialog to user
```

## Configuration

Required configuration in `config.yaml`:

```yaml
api:
  endpoint: "https://referlink.moph.go.th/api"
  api_key_encrypted: "<encrypted-api-key>"
  secret_key_encrypted: "<encrypted-secret-key>"
  hospcode: "11054"
  hospcode_9_digits: "110540000"
  his_provider: "hosxpv3"
```

## Error Handling

### Login Errors
- **401 Unauthorized:** Invalid API key or secret key
- **403 Forbidden:** API key expired or disabled
- **500 Server Error:** MOPH server error

### Data Send Errors
- **400 Bad Request:** Invalid data format
- **401 Unauthorized:** Token expired (need to re-login)
- **422 Unprocessable Entity:** Data validation failed
- **500 Server Error:** MOPH server error

### Update Status Errors
- **401 Unauthorized:** Token expired
- **500 Server Error:** MOPH server error

## Code Structure

### Functions

**`moph_login()`**
- Creates Tokio runtime for async HTTP operations
- Sends login request with credentials
- Returns authentication token

**`moph_send_data()`**
- Creates Tokio runtime for async HTTP operations
- Sends data array to specified endpoint
- Uses Bearer token authentication
- Returns success/error message

**`moph_update_status()`**
- Creates Tokio runtime for async HTTP operations
- Sends status update with timestamp and version info
- Uses Bearer token authentication
- Returns success/error message

### Data Structures

**`MophLoginRequest`**
- ip, api_key, secret_key, hospcode, source_api_name, api_version, his_provider

**`MophLoginResponse`**
- status_code, token, create, expire

**`MophDataRequest`**
- ip, hospcode, his_provider, data (array)

**`MophUpdateStatusRequest`**
- data (nested object)

**`MophUpdateStatusData`**
- api_date, server_date, hospcode, his, version, api_key

## Testing

1. **Test Configuration:**
   - Ensure all required config values are set in Settings
   - Verify API key and secret key are correct

2. **Test Export:**
   - Export data for a specific date range
   - Verify data appears in Export Results dialog

3. **Test Send:**
   - Click "ส่งเข้า MOPH ERP" button
   - UI will freeze (blocking mode) while sending
   - Wait for completion dialog

4. **Verify Results:**
   - Check console output for detailed logs
   - Review result dialog for success/failure summary
   - If errors occur, check error messages in console

## Troubleshooting

### "การเข้าสู่ระบบล้มเหลว"
- Verify API endpoint is correct
- Check API key and secret key in Settings
- Ensure hospcode matches your facility
- Check network connectivity

### "ส่งข้อมูลล้มเหลว"
- Token may have expired (tokens typically last 12 hours)
- Data format may be incorrect
- Check console for specific error messages

### "การอัปเดทสถานะล้มเหลว"
- Token may have expired
- Status update endpoint may be temporarily unavailable
- This is not critical - data was already sent successfully

## Security Notes

1. **API Keys:**
   - Store encrypted in config.yaml
   - Never commit unencrypted keys to version control
   - Use encryption helpers in `crypto` module

2. **Token Management:**
   - Tokens are short-lived (typically 12 hours)
   - Tokens are not stored permanently
   - New token is obtained for each send operation

3. **Network Security:**
   - All requests use HTTPS (TLS/SSL)
   - Uses rustls for TLS implementation
   - Timeout set to 30-60 seconds per request

## Performance Notes

- **Blocking Execution:** The send operation blocks the UI thread
- **Expected Duration:** Typically 5-30 seconds depending on data volume
- **Network Dependency:** Requires stable internet connection
- **Retry Logic:** No automatic retry - user must re-send if failure occurs

## Future Enhancements

Potential improvements for future versions:

1. **Non-blocking UI:** Use async with proper state management
2. **Progress Indicator:** Show real-time progress for each dataset
3. **Retry Logic:** Automatic retry for transient failures
4. **Batch Optimization:** Combine multiple days into single request
5. **Offline Queue:** Queue data when network unavailable
6. **Token Caching:** Reuse token for multiple operations
7. **Data Validation:** Pre-validate data before sending

## Support

For API-related issues:
- Contact MOPH HIS-Connect support team
- Refer to official MOPH API documentation
- Check API status page for service updates

For application issues:
- Check console logs for detailed error messages
- Verify configuration settings
- Review this documentation
