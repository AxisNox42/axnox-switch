# AxNox Switch

Claude 데스크톱 앱을 **여러 계정으로 동시에** 실행하는 Windows 앱입니다. (이전 이름: Claude Account Launcher)

- 계정마다 따로 프로필 폴더를 두고 Claude 데스크톱 앱을 실행합니다.
- 계정별 바탕화면 바로가기를 만들 수 있습니다. 바로가기로 열면 이 앱 창을 띄우지 않고 해당 계정으로 바로 실행됩니다.
- 로그인 링크(`claude://`)를 원하는 계정으로 전달합니다.
- 로그인 링크, 쿠키, 토큰은 로그나 화면에 남기지 않습니다.

> Anthropic의 공식 앱이 아닙니다. Claude는 Anthropic의 상표입니다.

## 설치
[Releases](../../releases)에서 `AxNox.Switch_x.y.z_x64-setup.exe`를 받아 실행합니다. 현재 사용자 계정에 설치되므로 관리자 권한이 필요 없습니다.

데이터 위치(제거해도 보존):
- 계정 목록·아바타: `%APPDATA%\ClaudeAccountLauncher`
- 프로필(기본): `%LOCALAPPDATA%\ClaudeAccountLauncher\profiles`

## 빌드
Rust(stable)와 Node.js가 필요합니다.
```powershell
npm install
npm run build   # NSIS 설치 파일 → target/release/bundle/nsis/
npm run exe     # 설치 파일 없이 exe만
```

## 구조
- `src/` — 코어 라이브러리 (계정 저장, Claude 실행, 링크 전달, 바로가기)
- `src-tauri/` — Tauri 2 셸
- `ui/` — HTML/CSS/JS 화면
- `docs/Releases/` — 버전별 변경점과 빌드 기록
