; AxNox Switch - NSIS hooks
;
; 사용자 데이터는 설치 폴더와 분리되어 있으며, 설치/업데이트/제거 시 건드리지 않습니다.
;   계정 목록·아바타 : %APPDATA%\ClaudeAccountLauncher
;   프로필(기본 위치): %LOCALAPPDATA%\ClaudeAccountLauncher\profiles  (계정별로 다른 폴더 지정 가능)
; 제거 화면의 "앱 데이터 삭제" 옵션은 WebView 캐시(%LOCALAPPDATA%\com.axnox.switch)만 지웁니다.

!macro NSIS_HOOK_POSTUNINSTALL
  DetailPrint "계정 목록과 프로필 폴더는 보존됩니다: $APPDATA\ClaudeAccountLauncher"
!macroend
