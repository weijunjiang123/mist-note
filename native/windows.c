#define UNICODE
#define _UNICODE
#include <windows.h>
#include <shellapi.h>
#include <time.h>

static HWND main_window, listener;
static NOTIFYICONDATAW tray;
static UINT taskbar_created;
static void (*dispatch)(int);
static long long alarm_at;
static const wchar_t class_name[] = L"MistNote.Desktop.Tray.7";

static void show(int command) {
    KillTimer(listener, 1);
    ShowWindow(main_window, IsIconic(main_window) ? SW_RESTORE : SW_SHOW);
    SetForegroundWindow(main_window);
    dispatch(command);
}
static void popup(void) {
    HMENU m = CreatePopupMenu();
    AppendMenuW(m, MF_STRING, 1, L"显示雾笺");
    AppendMenuW(m, MF_STRING, 2, L"快速新建");
    AppendMenuW(m, MF_STRING, 3, L"桌面胶囊");
    AppendMenuW(m, MF_STRING, 4, L"时间轴");
    AppendMenuW(m, MF_STRING, 5, L"设置");
    AppendMenuW(m, MF_SEPARATOR, 0, NULL);
    AppendMenuW(m, MF_STRING, 6, L"退出雾笺");
    POINT pt;
    GetCursorPos(&pt);
    SetForegroundWindow(listener);
    int action = TrackPopupMenu(m, TPM_RETURNCMD|TPM_RIGHTBUTTON|TPM_NONOTIFY,
                                pt.x, pt.y, 0, listener, NULL);
    PostMessageW(listener, WM_NULL, 0, 0);
    DestroyMenu(m);
    if (action) show(action);
}
static LRESULT CALLBACK proc(HWND w, UINT msg, WPARAM wp, LPARAM lp) {
    if (taskbar_created && msg == taskbar_created) {
        if (!Shell_NotifyIconW(NIM_ADD,&tray)) show(1);
        return 0;
    }
    switch (msg) {
    case WM_APP+1:
        if (lp == WM_LBUTTONUP) show(1);
        if (lp == WM_RBUTTONUP || lp == WM_CONTEXTMENU) popup();
        return 0;
    case WM_APP+2: show(1); return 0;
    case WM_TIMER:
        if (alarm_at && time(NULL) >= alarm_at) show(1);
        return 0;
    case WM_CLOSE: show(6); return 0;
    default: return DefWindowProcW(w,msg,wp,lp);
    }
}
int mist_reopen(void) {
    HWND w = FindWindowW(class_name,NULL);
    return w && PostMessageW(w,WM_APP+2,0,0);
}
int mist_install(void *handle, void (*callback)(int)) {
    dispatch=callback;
    main_window=(HWND)handle;
    WNDCLASSW wc={0};
    wc.lpfnWndProc=proc;
    wc.hInstance=GetModuleHandleW(NULL);
    wc.lpszClassName=class_name;
    if (!RegisterClassW(&wc)) return 0;
    listener=CreateWindowW(class_name,L"Mist",WS_POPUP,0,0,0,0,NULL,NULL,wc.hInstance,NULL);
    if (!listener) return 0;
    taskbar_created=RegisterWindowMessageW(L"TaskbarCreated");
    tray.cbSize=sizeof(tray);
    tray.hWnd=listener;
    tray.uID=1;
    tray.uFlags=NIF_MESSAGE|NIF_ICON|NIF_TIP;
    tray.uCallbackMessage=WM_APP+1;
    tray.hIcon=(HICON)SendMessageW(main_window,WM_GETICON,ICON_SMALL,0);
    if (!tray.hIcon) tray.hIcon=(HICON)SendMessageW(main_window,WM_GETICON,ICON_BIG,0);
    if (!tray.hIcon) tray.hIcon=LoadIconW(NULL,IDI_APPLICATION);
    lstrcpyW(tray.szTip,L"雾笺 · Mist");
    if (Shell_NotifyIconW(NIM_ADD,&tray)) return 1;
    DestroyWindow(listener);
    listener=NULL;
    return 0;
}
void mist_hide(long long due) {
    alarm_at=due;
    if (due) SetTimer(listener,1,1000,NULL);
    ShowWindow(main_window,SW_HIDE);
}
void mist_remove(void) {
    Shell_NotifyIconW(NIM_DELETE,&tray);
    DestroyWindow(listener);
    listener=NULL;
}
