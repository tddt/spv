import sys

def lum(h):
    h = h.lstrip('#')
    c = [int(h[i:i+2], 16) / 255 for i in (0, 2, 4)]
    c = [x / 12.92 if x <= 0.04045 else ((x + 0.055) / 1.055) ** 2.4 for x in c]
    return 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2]

def ratio(a, b):
    hi, lo = sorted([lum(a), lum(b)], reverse=True)
    return (hi + 0.05) / (lo + 0.05)

if __name__ == '__main__':
    r = ratio(sys.argv[1], sys.argv[2])
    print(f'{r:.2f}:1  正文{"通过" if r >= 4.5 else "不通过"}  大字/图标{"通过" if r >= 3 else "不通过"}')
