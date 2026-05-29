#include <windows.h>
#include <iostream>
#include <string>
#include <chrono>

// === НАСТРОЙКИ ЗОНЫ СКАНИРОВАНИЯ ===
const int REGION_LEFT   = 910;
const int REGION_TOP    = 0;
const int REGION_WIDTH  = 105;
const int REGION_HEIGHT = 43;

// === РУЧНАЯ НАСТРОЙКА ПОЛОЖЕНИЯ ЦИФР ===
// Меняй это число, чтобы двигать цифры влево или вправо!
// Например: -20 сдвинет влево, 20 сдвинет вправо.
const int CENTER_OFFSET = -187; 

// Параметры оверлея
const int OVERLAY_W = 100;
const int OVERLAY_H = 60;
const int OVERLAY_X = REGION_LEFT + (REGION_WIDTH / 2) - (OVERLAY_W / 2) + CENTER_OFFSET;
const int OVERLAY_Y = REGION_HEIGHT; // Высота ровно 43

// Конфигурация логики
const int THRESHOLD_R = 175;
const int THRESHOLD_G = 65;
const int THRESHOLD_B = 65;
const int TIMER_START_VALUE = 40;
const int COOLDOWN_MS = 1500; 

// Глобальные переменные
HWND hOverlayWnd = NULL;
bool g_timerActive = false;
int g_secondsLeft = TIMER_START_VALUE;
auto g_startTime = std::chrono::steady_clock::now();
auto g_lastSeenRed = std::chrono::steady_clock::now();
HDC g_memDC = NULL;
HBITMAP g_hBitmap = NULL;
void* g_pBits = NULL;

bool IsBombActive() {
    HDC hScreenDC = GetDC(NULL);
    if (!g_memDC) {
        g_memDC = CreateCompatibleDC(hScreenDC);
        BITMAPINFO bmi = {0};
        bmi.bmiHeader.biSize = sizeof(BITMAPINFOHEADER);
        bmi.bmiHeader.biWidth = REGION_WIDTH;
        bmi.bmiHeader.biHeight = -REGION_HEIGHT;
        bmi.bmiHeader.biPlanes = 1;
        bmi.bmiHeader.biBitCount = 32;
        g_hBitmap = CreateDIBSection(hScreenDC, &bmi, DIB_RGB_COLORS, &g_pBits, NULL, 0);
        SelectObject(g_memDC, g_hBitmap);
    }
    BitBlt(g_memDC, 0, 0, REGION_WIDTH, REGION_HEIGHT, hScreenDC, REGION_LEFT, REGION_TOP, SRCCOPY);
    ReleaseDC(NULL, hScreenDC);

    unsigned char* pixels = (unsigned char*)g_pBits;
    int matches = 0;
    for (int i = 0; i < REGION_WIDTH * REGION_HEIGHT; i++) {
        if (pixels[i * 4 + 2] > THRESHOLD_R && pixels[i * 4 + 1] < THRESHOLD_G && pixels[i * 4] < THRESHOLD_B) {
            matches++;
        }
    }
    return (matches > (REGION_WIDTH * REGION_HEIGHT * 0.04));
}

void DrawOverlay(HWND hwnd) {
    PAINTSTRUCT ps;
    HDC hdc = BeginPaint(hwnd, &ps);
    RECT rect;
    GetClientRect(hwnd, &rect);
    HDC hdcMem = CreateCompatibleDC(hdc);
    HBITMAP hbmMem = CreateCompatibleBitmap(hdc, rect.right, rect.bottom);
    SelectObject(hdcMem, hbmMem);

    HBRUSH hBg = CreateSolidBrush(RGB(0, 0, 0));
    FillRect(hdcMem, &rect, hBg);
    DeleteObject(hBg);

    if (g_timerActive) {
        std::string text = std::to_string(g_secondsLeft);
        HFONT hFont = CreateFontA(52, 0, 0, 0, FW_EXTRABOLD, FALSE, FALSE, FALSE, DEFAULT_CHARSET, OUT_OUTLINE_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, VARIABLE_PITCH, "Segoe UI");
        SelectObject(hdcMem, hFont);
        COLORREF color = (g_secondsLeft <= 10) ? RGB(255, 50, 50) : RGB(255, 255, 255);
        SetTextColor(hdcMem, color);
        SetBkMode(hdcMem, TRANSPARENT);
        DrawTextA(hdcMem, text.c_str(), -1, &rect, DT_CENTER | DT_TOP | DT_SINGLELINE);
        DeleteObject(hFont);
    }

    BitBlt(hdc, 0, 0, rect.right, rect.bottom, hdcMem, 0, 0, SRCCOPY);
    DeleteObject(hbmMem);
    DeleteDC(hdcMem);
    EndPaint(hwnd, &ps);
}

LRESULT CALLBACK WndProc(HWND hwnd, UINT msg, WPARAM wp, LPARAM lp) {
    if (msg == WM_PAINT) { DrawOverlay(hwnd); return 0; }
    if (msg == WM_DESTROY) { PostQuitMessage(0); return 0; }
    return DefWindowProc(hwnd, msg, wp, lp);
}

int main() {
    WNDCLASSA wc = {0};
    wc.lpfnWndProc = WndProc;
    wc.hInstance = GetModuleHandle(NULL);
    wc.lpszClassName = "ManualTuneTimer";
    RegisterClassA(&wc);

    hOverlayWnd = CreateWindowExA(
        WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_NOACTIVATE,
        "ManualTuneTimer", NULL, WS_POPUP,
        OVERLAY_X, OVERLAY_Y, OVERLAY_W, OVERLAY_H, 
        NULL, NULL, wc.hInstance, NULL
    );

    SetLayeredWindowAttributes(hOverlayWnd, RGB(0, 0, 0), 0, LWA_COLORKEY);
    ShowWindow(hOverlayWnd, SW_SHOW);

    while (true) {
        MSG msg;
        while (PeekMessage(&msg, NULL, 0, 0, PM_REMOVE)) {
            if (msg.message == WM_QUIT) return 0;
            DispatchMessage(&msg);
        }

        bool redDetected = IsBombActive();
        auto now = std::chrono::steady_clock::now();

        if (redDetected) {
            g_lastSeenRed = now;
            if (!g_timerActive) {
                g_timerActive = true;
                g_startTime = now;
                g_secondsLeft = TIMER_START_VALUE;
                InvalidateRect(hOverlayWnd, NULL, FALSE);
            }
        } 
        
        if (g_timerActive) {
            auto durationOffline = std::chrono::duration_cast<std::chrono::milliseconds>(now - g_lastSeenRed).count();
            if (durationOffline > COOLDOWN_MS) {
                g_timerActive = false;
                InvalidateRect(hOverlayWnd, NULL, FALSE);
            } else {
                int elapsed = (int)std::chrono::duration_cast<std::chrono::seconds>(now - g_startTime).count();
                int currentSec = TIMER_START_VALUE - elapsed;
                if (currentSec != g_secondsLeft) {
                    g_secondsLeft = (currentSec < 0) ? 0 : currentSec;
                    InvalidateRect(hOverlayWnd, NULL, FALSE);
                }
            }
        }
        Sleep(10);
    }
    return 0;
}
