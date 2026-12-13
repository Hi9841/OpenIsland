import argparse
import re
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = ROOT / '.release/rune-local/target'
EXE = TARGET / 'release/openisland.exe'
GROUPS = {
    'Island': 'compact working rail tooltip',
    'Home': 'home playing sync unmatched timed clock calendar resources focus',
    'Time': 'expanded stopwatch alarms',
    'Widgets': 'widgets tasks events notes',
    'Clipboard': 'clipboard copies',
    'Files': 'files shelf',
    'Agents': 'agents host',
    'Tools': 'tools disabled language camera camera-error mixer mixing search',
    'Settings': 'settings layout localized light update',
}
STORIES = {story: group for group, names in GROUPS.items() for story in names.split()}
THEMES = ('dark', 'light')


def render(story, theme, output, reduced=False):
    output.parent.mkdir(parents=True, exist_ok=True)
    env = dict(os.environ, OPENISLAND_THEME=theme)
    env.pop('OPENISLAND_REDUCED', None)
    if reduced:
        env['OPENISLAND_REDUCED'] = '1'
    scene = 'settings' if story == 'light' and theme == 'dark' else story
    args = [] if scene == 'compact' else ['--scene', scene]
    return subprocess.Popen([EXE, *args, '--scale', '2', '--snap', output], env=env,
                            creationflags=subprocess.CREATE_NO_WINDOW)


def shot(story, theme, output, reduced=False):
    process = render(story, theme, output, reduced)
    if process.wait(timeout=25) or not output.exists():
        raise RuntimeError(f'Could not render {story} in {theme}')


def design_tokens(theme):
    source = (ROOT / 'rune/src/view.rs').read_text(encoding='utf8')
    colors = dict(re.findall(r'const (\w+): &str = "(#[A-Fa-f0-9]{6})";', source))
    if theme == 'light':
        colors.update(re.findall(r'(\w+) => "(#[A-Fa-f0-9]{6})"', source))
    sizes = dict(re.findall(r'const (\w+): f32 = (\d+)\.;', source))
    outer, inset, inner = (int(sizes[key]) for key in ['OUTER','INSET','INNER'])
    radii = f'Corners   {outer} shell   /   {outer-inset} card   /   {outer-inset-inner} control'
    springs = re.findall(r'const (\w+): Spring = Spring::new\(([\d.]+),', source)
    motion = '   /   '.join(f'{round(float(duration)*1000)} ms {name.lower()}' for name,duration in springs)
    return colors, radii, motion


def gallery(options, folder):
    import tkinter as tk
    from tkinter import ttk
    from PIL import Image, ImageTk

    root = tk.Tk()
    root.title('OpenIsland / Design map')
    root.geometry(options.size)
    root.configure(bg='#121214')
    root.minsize(*((500, 260) if options.bare else (930, 480)))
    sidebar = tk.Frame(root, bg='#18181b', padx=14, pady=14)
    if not options.bare:
        sidebar.pack(side='left', fill='y')
    tk.Label(sidebar, text='OPENISLAND   /   UI', anchor='w', font=('Consolas', 12, 'bold'), bg='#18181b', fg='white').pack(fill='x')
    query = tk.StringVar()
    search = ttk.Entry(sidebar, textvariable=query)
    search.pack(fill='x', pady=12)
    listing = tk.Listbox(sidebar, width=26, font=('Segoe UI', 11), bg='#18181b', fg='#dddddd',
                         selectbackground='#bb1639', selectforeground='white', borderwidth=0,
                         highlightthickness=0, activestyle='none', exportselection=False)
    listing.pack(fill='both', expand=True)
    toolbar = tk.Frame(root,bg='#121214',padx=20,pady=14)
    if not options.bare:
        toolbar.pack(fill='x')
    title = tk.Label(toolbar,bg='#121214',fg='white',font=('Segoe UI',14,'bold'))
    title.pack(side='left')
    theme = tk.StringVar(value=options.theme)
    reduced = tk.BooleanVar(value=options.reduced)
    inspector = tk.Frame(root,bg='#18181b',padx=18,pady=16)
    if not options.bare:
        inspector.pack(side='bottom',fill='x')
    def inspect_theme(*args):
        for child in inspector.winfo_children():
            child.destroy()
        colors, radii, springs = design_tokens(theme.get())
        for column,(name,hex_code) in enumerate(colors.items()):
            inspector.columnconfigure(column,weight=1,uniform='swatch')
            tk.Frame(inspector,bg=hex_code,height=20).grid(row=0,column=column,sticky='ew',padx=3)
            tk.Label(inspector,text=f'{name}\n{hex_code}',font=('Consolas',9),bg='#18181b',fg='#dddddd').grid(row=1,column=column,pady=5)
        for index,detail in enumerate([radii, 'Motion    ' + springs],start=2):
            tk.Label(inspector,text=detail,font=('Consolas',10),bg='#18181b',fg='#bbbbbf').grid(row=index,column=0,columnspan=len(colors),sticky='w')
    inspect_theme()
    theme.trace_add('write',inspect_theme)
    canvas = tk.Canvas(root, background='#85858b', highlightthickness=0)
    canvas.pack(fill='both',expand=True)
    cache = {}
    selected = options.story
    running = None
    visible = []

    def draw(event=None):
        key = selected, theme.get(), reduced.get()
        canvas.delete('all')
        width = canvas.winfo_width()
        if key not in cache:
            canvas.create_text(width/2, 80, text='Rendering in Rune...',fill='white')
            return
        image = cache[key]
        scale = min(options.zoom/2, width/image.width,canvas.winfo_height()/image.height)
        size = tuple(max(1,round(dim*scale)) for dim in image.size)
        canvas.preview = ImageTk.PhotoImage(image.resize(size,Image.Resampling.LANCZOS))
        canvas.create_image(width/2,0,anchor='n',image=canvas.preview)

    def refresh(*args):
        nonlocal running
        title.configure(text=f'{STORIES[selected]}   /   {selected}')
        draw()
        key = selected,theme.get(),reduced.get()
        if running or key in cache:
            return
        output = folder / f'{selected}-{theme.get()}-{reduced.get()}.png'
        running = render(selected,theme.get(),output,reduced.get())

        def finish():
            nonlocal running
            if running.poll() is None:
                root.after(45,finish)
                return
            status = running.returncode
            running = None
            if status or not output.exists():
                title.configure(text='Render failed. Rebuild OpenIsland.')
                return
            with Image.open(output) as image:
                cache[key] = image.convert('RGBA')
            refresh()
        root.after(45,finish)

    def choose(event):
        nonlocal selected
        if listing.curselection():
            selected = visible[listing.curselection()[0]]
            refresh()

    def filter_list(*args):
        listing.delete(0,'end')
        visible.clear()
        for story,group in STORIES.items():
            label = f'{group}  /  {story}'
            if query.get().casefold() in label.casefold():
                visible.append(story)
                listing.insert('end',label)
        if selected in visible:
            index = visible.index(selected)
            listing.selection_set(index)
            listing.activate(index)
            listing.see(index)

    ttk.Combobox(toolbar,values=THEMES,textvariable=theme,state='readonly',width=8).pack(side='right')
    tk.Checkbutton(toolbar,text='Reduced motion',variable=reduced,bg='#121214',fg='white',selectcolor='#333338',activebackground='#121214',activeforeground='white').pack(side='right',padx=14)
    query.trace_add('write',filter_list)
    theme.trace_add('write',refresh)
    reduced.trace_add('write',refresh)
    listing.bind('<<ListboxSelect>>',choose)
    canvas.bind('<Configure>',draw)
    root.bind('<Control-f>',lambda event: search.focus_set())
    filter_list()
    refresh()
    root.mainloop()
    if running and running.poll() is None:
        running.terminate()
        running.wait()


def main():
    parser = argparse.ArgumentParser()
    actions = parser.add_subparsers(dest='action',required=True)
    for name in ['open','shot','shots']:
        action = actions.add_parser(name)
        if name != 'shots':
            action.add_argument('story',choices=STORIES)
        action.add_argument('theme',choices=THEMES)
        action.add_argument('--reduced',action='store_true')
        if name == 'open':
            action.add_argument('--size',default='1120x660')
            action.add_argument('--zoom',type=float,default=1.25)
            action.add_argument('--bare',action='store_true')
        else:
            action.add_argument('out',type=Path)
    actions.add_parser('motion').add_argument('out',type=Path)
    actions.add_parser('check').add_argument('--update',action='store_true')
    options = parser.parse_args()
    if options.action == 'open':
        with tempfile.TemporaryDirectory() as folder:
            gallery(options,Path(folder))
    elif options.action == 'shot':
        shot(options.story,options.theme,options.out,options.reduced)
    elif options.action == 'shots':
        for story in STORIES:
            shot(story,options.theme,options.out / f'{story}.png',options.reduced)
    elif options.action == 'motion':
        subprocess.run([EXE,'--script',ROOT/'verify/rune-hover.json','--frames','144','--fps','60','--video',options.out],check=True,creationflags=subprocess.CREATE_NO_WINDOW)
    else:
        from gallery_checks import check
        check(options.update)


if __name__ == '__main__':
    main()
