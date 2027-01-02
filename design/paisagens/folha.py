import sys; from PIL import Image
P='D:/RustBuild/paisagens/'; n=sys.argv[1:]; W=Image.new('RGB',(2*1010,((len(n)+1)//2)*440))
for k,m in enumerate(n): W.paste(Image.open(P+m+'-previa.png').resize((1000,430)),((k%2)*1010,(k//2)*440))
W.save(P+'folha.png')
